// @author kongweiguang

//! Safety boundary contracts for zero-WebView native instant preview (image pixel caps, CSV cell limits, and chunk-resumable `RFC-4180` quote-state scanner).
//!
//! Design constraints:
//! 1. Untrusted oversized images or malformed CSV files must never allocate unbounded memory; `MAX_PREVIEW_IMAGE_PIXELS` and
//!    `MAX_CSV_CELL_BYTES` enforce hard guards at decode entry points;
//! 2. Real-world CSV cells often embed newlines (`"line1\nline2"`) and escaped quotes (`""`) inside double quotes, and sparse `64 KiB`
//!    sliding-window scans can split quoted cells across chunk boundaries; `scan_csv_record_chunk` carries `CsvQuoteState` for lossless cross-chunk continuation.

use core::fmt;

/// Maximum total pixels allowed when decoding a single preview bitmap (`64` MP, i.e., `8192 x 8192`, capping peak `RGBA8` buffers at `256 MiB`).
pub const MAX_PREVIEW_IMAGE_PIXELS: u64 = 64 * 1024 * 1024;

/// Maximum bytes allowed per extracted CSV / TSV cell (`1 MiB`, preventing unclosed quotes on `GiB`-scale files from exhausting heap memory).
pub const MAX_CSV_CELL_BYTES: usize = 1024 * 1024;

/// Native instant preview content category (`#[non_exhaustive]` reserves room for future binary Hex / Parquet table previews).
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PreviewKind {
    /// Streaming chunk-virtualized Markdown document preview.
    Markdown,
    /// Million-row CSV / TSV preview reusing `kpui_data` virtual tables.
    DelimitedTable,
    /// Raster image or SVG vector preview supporting smooth zoom and pixel-grid inspection.
    RasterOrVectorImage,
}

/// Error model for preview resource boundary checks.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewError {
    /// Image width or height is `0`, or total pixel count exceeds the `MAX_PREVIEW_IMAGE_PIXELS` decompression-bomb guard.
    ImageBudgetExceeded {
        /// Image width in pixels.
        width: u32,
        /// Image height in pixels.
        height: u32,
    },
    /// A single CSV cell exceeds the `MAX_CSV_CELL_BYTES` safety cap.
    CsvCellTooLarge {
        /// Observed byte length of the cell.
        bytes: usize,
    },
}

impl fmt::Display for PreviewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::ImageBudgetExceeded { width, height } => {
                write!(
                    f,
                    "preview image dimensions {width}x{height} are zero or exceed {MAX_PREVIEW_IMAGE_PIXELS} pixels"
                )
            }
            Self::CsvCellTooLarge { bytes } => {
                write!(
                    f,
                    "CSV cell size ({bytes} bytes) exceeds safety limit ({MAX_CSV_CELL_BYTES} bytes)"
                )
            }
        }
    }
}

impl core::error::Error for PreviewError {}

/// Validates that preview image dimensions are non-zero and within `MAX_PREVIEW_IMAGE_PIXELS`, returning total pixel count on success.
pub const fn validate_preview_image_dimensions(
    width: u32,
    height: u32,
) -> Result<u64, PreviewError> {
    if width == 0 || height == 0 {
        return Err(PreviewError::ImageBudgetExceeded { width, height });
    }
    let total_pixels = (width as u64) * (height as u64);
    if total_pixels > MAX_PREVIEW_IMAGE_PIXELS {
        return Err(PreviewError::ImageBudgetExceeded { width, height });
    }
    Ok(total_pixels)
}

/// Double-quote parity state for the sparse chunked `RFC-4180` CSV scanner (supports lossless continuation across `64 KiB` checkpoint windows).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CsvQuoteState {
    /// Outside any quoted cell; `\n`, `\r\n`, or standalone `\r` terminates the current logical record.
    #[default]
    OutsideQuotes,
    /// Inside a quoted cell; embedded line breaks and commas belong to cell content rather than record boundaries.
    InsideQuotes,
}

/// Result of scanning a single CSV record chunk (next scan offset, exit quote state, and record-completion flag).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CsvRecordScan {
    /// If `record_complete` is `true`, points to the byte immediately after the record's trailing newline;
    /// if `false`, equals `bytes.len()` (caller must continue scanning the next chunk with `quote_state`).
    pub next_offset: usize,
    /// Quote parity state upon reaching `next_offset`, suitable as `initial_state` for the next `64 KiB` chunk.
    pub quote_state: CsvQuoteState,
    /// Whether the current logical record closed on an unquoted line break within this input chunk.
    pub record_complete: bool,
}

/// Scans one `RFC-4180` logical CSV record chunk from `bytes[start..]` starting in `initial_state`.
///
/// State-machine and cross-chunk continuation rules:
/// - Embedded `\n`, `\r\n`, and commas inside `CsvQuoteState::InsideQuotes` belong to the same cell and **never break the record**;
/// - Consecutive quotes `""` inside a quoted field represent an escaped literal quote and preserve parity (even when split across two adjacent chunks, flipping twice restores `InsideQuotes` on the next chunk's first byte);
/// - If no unquoted line break is reached before the chunk ends, returns `record_complete = false` with the current `quote_state` for lossless continuation in the next `64 KiB` window.
#[must_use]
pub const fn scan_csv_record_chunk(
    bytes: &[u8],
    start: usize,
    initial_state: CsvQuoteState,
) -> CsvRecordScan {
    let len = bytes.len();
    if start >= len {
        return CsvRecordScan {
            next_offset: len,
            quote_state: initial_state,
            record_complete: false,
        };
    }

    let mut idx = start;
    let mut in_quotes = matches!(initial_state, CsvQuoteState::InsideQuotes);

    while idx < len {
        let byte = bytes[idx];
        if in_quotes {
            if byte == b'"' {
                if idx + 1 < len && bytes[idx + 1] == b'"' {
                    // RFC-4180 escaped quote pair `""` inside a quoted cell.
                    idx += 2;
                    continue;
                }
                in_quotes = false;
            }
            idx += 1;
        } else {
            match byte {
                b'"' => {
                    in_quotes = true;
                    idx += 1;
                }
                b'\n' => {
                    return CsvRecordScan {
                        next_offset: idx + 1,
                        quote_state: CsvQuoteState::OutsideQuotes,
                        record_complete: true,
                    };
                }
                b'\r' => {
                    let next_offset = if idx + 1 < len && bytes[idx + 1] == b'\n' {
                        idx + 2
                    } else {
                        idx + 1
                    };
                    return CsvRecordScan {
                        next_offset,
                        quote_state: CsvQuoteState::OutsideQuotes,
                        record_complete: true,
                    };
                }
                _ => {
                    idx += 1;
                }
            }
        }
    }

    let quote_state = if in_quotes {
        CsvQuoteState::InsideQuotes
    } else {
        CsvQuoteState::OutsideQuotes
    };
    CsvRecordScan {
        next_offset: len,
        quote_state,
        record_complete: false,
    }
}

/// Scans one `RFC-4180` CSV record end offset within a single contiguous slice `bytes[start..]` starting from `CsvQuoteState::OutsideQuotes`.
#[must_use]
pub const fn scan_csv_record_end(bytes: &[u8], start: usize) -> usize {
    scan_csv_record_chunk(bytes, start, CsvQuoteState::OutsideQuotes).next_offset
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_record_scanner_preserves_embedded_newlines_and_escaped_quotes() {
        let csv = b"id,note,status\n1,\"quoted\ncell\",ok\r\n2,\"he said \"\"hi\r\nthere\"\"\",done\n3,tail";

        let r0_end = scan_csv_record_end(csv, 0);
        assert_eq!(&csv[0..r0_end], b"id,note,status\n");

        let r1_end = scan_csv_record_end(csv, r0_end);
        assert_eq!(&csv[r0_end..r1_end], b"1,\"quoted\ncell\",ok\r\n");

        let r2_end = scan_csv_record_end(csv, r1_end);
        assert_eq!(
            &csv[r1_end..r2_end],
            b"2,\"he said \"\"hi\r\nthere\"\"\",done\n"
        );

        let r3_end = scan_csv_record_end(csv, r2_end);
        assert_eq!(&csv[r2_end..r3_end], b"3,tail");
        assert_eq!(r3_end, csv.len());
        assert_eq!(scan_csv_record_end(csv, csv.len()), csv.len());
    }

    #[test]
    fn csv_record_chunk_scanner_continues_multiline_quotes_across_chunk_boundaries() {
        let chunk1 = b"\"hello\n";
        let chunk2 = b"world\",42\nnext,99\n";

        let scan1 = scan_csv_record_chunk(chunk1, 0, CsvQuoteState::OutsideQuotes);
        assert_eq!(
            scan1,
            CsvRecordScan {
                next_offset: chunk1.len(),
                quote_state: CsvQuoteState::InsideQuotes,
                record_complete: false,
            }
        );

        let scan2 = scan_csv_record_chunk(chunk2, 0, scan1.quote_state);
        assert_eq!(
            scan2,
            CsvRecordScan {
                next_offset: b"world\",42\n".len(),
                quote_state: CsvQuoteState::OutsideQuotes,
                record_complete: true,
            }
        );
        assert_eq!(&chunk2[..scan2.next_offset], b"world\",42\n");

        let scan3 = scan_csv_record_chunk(chunk2, scan2.next_offset, scan2.quote_state);
        assert_eq!(
            scan3,
            CsvRecordScan {
                next_offset: chunk2.len(),
                quote_state: CsvQuoteState::OutsideQuotes,
                record_complete: true,
            }
        );

        // Verify escaped quote pair `""` split right across two 64 KiB checkpoint chunks.
        let esc_chunk1 = b"\"he said \"";
        let esc_chunk2 = b"\"hi\nthere\"\"\",done\n";
        let esc_scan1 = scan_csv_record_chunk(esc_chunk1, 0, CsvQuoteState::OutsideQuotes);
        assert!(!esc_scan1.record_complete);
        let esc_scan2 = scan_csv_record_chunk(esc_chunk2, 0, esc_scan1.quote_state);
        assert_eq!(
            esc_scan2,
            CsvRecordScan {
                next_offset: esc_chunk2.len(),
                quote_state: CsvQuoteState::OutsideQuotes,
                record_complete: true,
            }
        );
    }

    #[test]
    fn preview_image_dimension_guard_rejects_zero_and_oversized_surfaces() {
        assert_eq!(validate_preview_image_dimensions(1920, 1080), Ok(2_073_600));
        assert_eq!(
            validate_preview_image_dimensions(8192, 8192),
            Ok(MAX_PREVIEW_IMAGE_PIXELS)
        );
        assert_eq!(
            validate_preview_image_dimensions(0, 100),
            Err(PreviewError::ImageBudgetExceeded {
                width: 0,
                height: 100,
            })
        );
        assert_eq!(
            validate_preview_image_dimensions(16_384, 8192),
            Err(PreviewError::ImageBudgetExceeded {
                width: 16_384,
                height: 8192,
            })
        );
    }
}
