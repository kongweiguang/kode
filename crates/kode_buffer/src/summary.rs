// @author kongweiguang

//! Text metric summaries for `PieceTable` `B-Tree` internal and leaf nodes (monoid combine contract).

/// Text metric summary for a `PieceTable` `B-Tree` node (associative; supports exact line counts across split `CRLF` and untruncated 64-bit line widths).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PieceSummary {
    bytes: u64,
    utf16_units: u64,
    line_breaks: u64,
    max_line_bytes: u64,
    first_line_bytes: u64,
    last_line_bytes: u64,
    starts_with_lf: bool,
    ends_with_cr: bool,
}

impl PieceSummary {
    /// Identity summary for an empty text span (leaves any `combine` operand unchanged).
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            bytes: 0,
            utf16_units: 0,
            line_breaks: 0,
            max_line_bytes: 0,
            first_line_bytes: 0,
            last_line_bytes: 0,
            starts_with_lf: false,
            ends_with_cr: false,
        }
    }

    /// Constructs a summary for a single-byte `ASCII` span containing no line breaks (`\r` or `\n`).
    /// Rationale: allows paged read-only `mmap` to build `O(1)` summaries for huge newline-free segments and ensures `> 4 GiB` single lines in `16 GiB` files never saturate at `u32::MAX`.
    #[must_use]
    pub const fn newline_free_ascii(bytes: u64) -> Self {
        if bytes == 0 {
            return Self::empty();
        }
        Self {
            bytes,
            utf16_units: bytes,
            line_breaks: 0,
            max_line_bytes: bytes,
            first_line_bytes: bytes,
            last_line_bytes: bytes,
            starts_with_lf: false,
            ends_with_cr: false,
        }
    }

    /// Scans a valid `UTF-8` slice into an exact leaf summary, counting `\r\n` as a single break while also handling standalone `\r` or `\n`.
    #[must_use]
    pub fn from_utf8(text: &str) -> Self {
        if text.is_empty() {
            return Self::empty();
        }

        let raw = text.as_bytes();
        let mut utf16_units: u64 = 0;
        let mut line_breaks: u64 = 0;
        let mut first_line_bytes: u64 = 0;
        let mut current_line_bytes: u64 = 0;
        let mut max_line_bytes: u64 = 0;
        let mut saw_break = false;
        let mut prev_was_cr = false;

        for ch in text.chars() {
            utf16_units += ch.len_utf16() as u64;
            if ch == '\r' || (ch == '\n' && !prev_was_cr) {
                if !saw_break {
                    first_line_bytes = current_line_bytes;
                    saw_break = true;
                }
                max_line_bytes = max_line_bytes.max(current_line_bytes);
                current_line_bytes = 0;
                line_breaks += 1;
                prev_was_cr = ch == '\r';
            } else if ch == '\n' {
                prev_was_cr = false;
            } else {
                prev_was_cr = false;
                current_line_bytes = current_line_bytes.saturating_add(ch.len_utf8() as u64);
            }
        }

        if !saw_break {
            first_line_bytes = current_line_bytes;
        }
        max_line_bytes = max_line_bytes.max(current_line_bytes);

        Self {
            bytes: raw.len() as u64,
            utf16_units,
            line_breaks,
            max_line_bytes,
            first_line_bytes,
            last_line_bytes: current_line_bytes,
            starts_with_lf: raw[0] == b'\n',
            ends_with_cr: raw[raw.len() - 1] == b'\r',
        }
    }

    /// Combines the summaries of two adjacent subtrees or Pieces.
    /// Key invariant: when the left chunk ends with `\r` and the right chunk starts with `\n`, they form a single bridged `CRLF`, so total `line_breaks` decreases by `1`.
    #[must_use]
    pub const fn combine(self, rhs: Self) -> Self {
        if self.bytes == 0 {
            return rhs;
        }
        if rhs.bytes == 0 {
            return self;
        }

        let crlf_deduct = if self.ends_with_cr && rhs.starts_with_lf {
            1
        } else {
            0
        };
        let line_breaks = self.line_breaks + rhs.line_breaks - crlf_deduct;

        let bridged_line_bytes = self.last_line_bytes.saturating_add(rhs.first_line_bytes);
        let first_line_bytes = if self.line_breaks == 0 {
            bridged_line_bytes
        } else {
            self.first_line_bytes
        };
        let last_line_bytes = if rhs.line_breaks == 0 {
            bridged_line_bytes
        } else {
            rhs.last_line_bytes
        };
        let mut max_line_bytes = if self.max_line_bytes >= rhs.max_line_bytes {
            self.max_line_bytes
        } else {
            rhs.max_line_bytes
        };
        if bridged_line_bytes > max_line_bytes {
            max_line_bytes = bridged_line_bytes;
        }

        Self {
            bytes: self.bytes.saturating_add(rhs.bytes),
            utf16_units: self.utf16_units.saturating_add(rhs.utf16_units),
            line_breaks,
            max_line_bytes,
            first_line_bytes,
            last_line_bytes,
            starts_with_lf: self.starts_with_lf,
            ends_with_cr: rhs.ends_with_cr,
        }
    }

    /// Returns the total `UTF-8` byte length of the span.
    #[must_use]
    pub const fn bytes(&self) -> u64 {
        self.bytes
    }

    /// Returns the total `UTF-16` code units of the span (for `O(log N)` Windows IME and LSP `UTF-16` column conversion).
    #[must_use]
    pub const fn utf16_units(&self) -> u64 {
        self.utf16_units
    }

    /// Returns the total logical line breaks in the span (`\r\n`, standalone `\n`, and standalone `\r` each count as `1`).
    #[must_use]
    pub const fn line_breaks(&self) -> u64 {
        self.line_breaks
    }

    /// Returns the longest single-line byte length excluding line endings (full `u64` precision avoids `u32::MAX` saturation for `> 4 GiB` lines in `16 GiB` files).
    #[must_use]
    pub const fn max_line_bytes(&self) -> u64 {
        self.max_line_bytes
    }

    /// Returns the 64-bit byte length of the first line before its first line break.
    #[must_use]
    pub const fn first_line_bytes(&self) -> u64 {
        self.first_line_bytes
    }

    /// Returns the 64-bit byte length of the last line after its last line break.
    #[must_use]
    pub const fn last_line_bytes(&self) -> u64 {
        self.last_line_bytes
    }

    /// Returns `true` if the first byte is `\n` (`0x0A`), used to merge a `CRLF` split across the preceding chunk's trailing `\r`.
    #[must_use]
    pub const fn starts_with_lf(&self) -> bool {
        self.starts_with_lf
    }

    /// Returns `true` if the last byte is `\r` (`0x0D`), used to merge a `CRLF` split across the following chunk's leading `\n`.
    #[must_use]
    pub const fn ends_with_cr(&self) -> bool {
        self.ends_with_cr
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn piece_summary_combines_split_crlf_across_piece_boundaries_associatively() {
        let p1 = PieceSummary::from_utf8("alpha\r");
        let p2 = PieceSummary::from_utf8("\nbeta_long\r");
        let p3 = PieceSummary::from_utf8("\ngamma🦀");

        assert!(p1.ends_with_cr());
        assert!(p2.starts_with_lf());
        assert!(p2.ends_with_cr());
        assert!(p3.starts_with_lf());

        let left_assoc = p1.combine(p2).combine(p3);
        let right_assoc = p1.combine(p2.combine(p3));
        let whole = PieceSummary::from_utf8("alpha\r\nbeta_long\r\ngamma🦀");

        assert_eq!(left_assoc, whole);
        assert_eq!(right_assoc, whole);
        assert_eq!(whole.line_breaks(), 2);
        assert_eq!(whole.max_line_bytes(), 9);
        assert_eq!(whole.bytes(), 27);
        assert_eq!(whole.utf16_units(), 25);
    }

    #[test]
    fn piece_summary_preserves_exact_64_bit_line_length_above_4_gib() {
        const THREE_GIB: u64 = 3 * 1024 * 1024 * 1024;
        const SIX_GIB: u64 = 6 * 1024 * 1024 * 1024;

        let left = PieceSummary::newline_free_ascii(THREE_GIB);
        let right = PieceSummary::newline_free_ascii(THREE_GIB);
        let combined = left.combine(right);

        assert!(SIX_GIB > u64::from(u32::MAX));
        assert_eq!(combined.bytes(), SIX_GIB);
        assert_eq!(combined.utf16_units(), SIX_GIB);
        assert_eq!(combined.line_breaks(), 0);
        assert_eq!(combined.first_line_bytes(), SIX_GIB);
        assert_eq!(combined.last_line_bytes(), SIX_GIB);
        assert_eq!(combined.max_line_bytes(), SIX_GIB);

        let framed = PieceSummary::from_utf8("header\r\n")
            .combine(combined)
            .combine(PieceSummary::from_utf8("\r\nfooter"));
        assert_eq!(framed.line_breaks(), 2);
        assert_eq!(framed.first_line_bytes(), 6);
        assert_eq!(framed.last_line_bytes(), 6);
        assert_eq!(framed.max_line_bytes(), SIX_GIB);
    }
}
