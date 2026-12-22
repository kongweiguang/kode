// @author kongweiguang

//! Bounds validation model for 64-bit document cursors and directed selections.

use crate::{BufferError, ByteOffset};

/// Single 64-bit cursor or directed selection (`anchor == head` is a collapsed caret; `anchor > head` indicates a backward drag).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CursorSelection {
    anchor: ByteOffset,
    head: ByteOffset,
}

impl CursorSelection {
    /// Constructs a directed selection (call `validate` against target document length before writing or addressing).
    #[must_use]
    pub const fn new(anchor: ByteOffset, head: ByteOffset) -> Self {
        Self { anchor, head }
    }

    /// Constructs a collapsed caret at the specified 64-bit byte offset.
    #[must_use]
    pub const fn caret(offset: ByteOffset) -> Self {
        Self {
            anchor: offset,
            head: offset,
        }
    }

    /// Returns the anchor byte offset of the selection.
    #[must_use]
    pub const fn anchor(self) -> ByteOffset {
        self.anchor
    }

    /// Returns the active head byte offset of the selection.
    #[must_use]
    pub const fn head(self) -> ByteOffset {
        self.head
    }

    /// Returns the smaller starting byte offset covered by the selection.
    #[must_use]
    pub const fn min_byte(self) -> ByteOffset {
        if self.anchor.0 <= self.head.0 {
            self.anchor
        } else {
            self.head
        }
    }

    /// Returns the larger ending byte offset covered by the selection.
    #[must_use]
    pub const fn max_byte(self) -> ByteOffset {
        if self.anchor.0 >= self.head.0 {
            self.anchor
        } else {
            self.head
        }
    }

    /// Returns `true` if the selection is collapsed to a single caret.
    #[must_use]
    pub const fn is_collapsed(self) -> bool {
        self.anchor.0 == self.head.0
    }

    /// Validates that both `anchor` and `head` lie within the closed interval `0..=doc_len`.
    pub const fn validate(self, doc_len: ByteOffset) -> Result<Self, BufferError> {
        if self.anchor.0 > doc_len.0 {
            return Err(BufferError::SelectionOutOfBounds {
                offset: self.anchor,
                doc_len,
            });
        }
        if self.head.0 > doc_len.0 {
            return Err(BufferError::SelectionOutOfBounds {
                offset: self.head,
                doc_len,
            });
        }
        Ok(self)
    }

    /// Validates both document length bounds and `UTF-8` character boundaries against an in-memory string slice.
    pub fn validate_on_str(self, text: &str) -> Result<Self, BufferError> {
        let doc_len = ByteOffset(text.len() as u64);
        let checked = self.validate(doc_len)?;
        let anchor_idx =
            usize::try_from(checked.anchor.0).map_err(|_| BufferError::OffsetOverflow)?;
        let head_idx = usize::try_from(checked.head.0).map_err(|_| BufferError::OffsetOverflow)?;
        if !text.is_char_boundary(anchor_idx) {
            return Err(BufferError::InvalidUtf8Boundary {
                offset: checked.anchor,
            });
        }
        if !text.is_char_boundary(head_idx) {
            return Err(BufferError::InvalidUtf8Boundary {
                offset: checked.head,
            });
        }
        Ok(checked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_offset_and_selection_support_16_gib_documents_without_u32_truncation() {
        let sixteen_gib: u64 = 16 * 1024 * 1024 * 1024;
        let doc_len = ByteOffset(sixteen_gib);
        let anchor = ByteOffset(12 * 1024 * 1024 * 1024 + 17);
        let head = anchor.checked_add(4096).unwrap();

        assert!(anchor.0 > u64::from(u32::MAX));
        let sel = CursorSelection::new(head, anchor)
            .validate(doc_len)
            .unwrap();
        assert_eq!(sel.min_byte(), anchor);
        assert_eq!(sel.max_byte(), head);
        assert_eq!(sel.min_byte().abs_diff(sel.max_byte()), 4096);

        let out_of_bounds = ByteOffset(sixteen_gib + 1);
        assert_eq!(
            CursorSelection::caret(out_of_bounds).validate(doc_len),
            Err(BufferError::SelectionOutOfBounds {
                offset: out_of_bounds,
                doc_len,
            })
        );
    }

    #[test]
    fn selection_detects_mid_codepoint_utf8_boundary() {
        let text = "你好";
        let bad = CursorSelection::caret(ByteOffset(1)).validate_on_str(text);
        assert_eq!(
            bad,
            Err(BufferError::InvalidUtf8Boundary {
                offset: ByteOffset(1),
            })
        );
        assert!(
            CursorSelection::new(ByteOffset(0), ByteOffset(3))
                .validate_on_str(text)
                .is_ok()
        );
    }
}
