// @author kongweiguang

//! Highlighting model and stateful incremental lexer strategy contract (`SyntaxBackend`) for the 240Hz virtualized code editor.
//!
//! Design constraints:
//! 1. To support `16 GiB` files with compact 12-byte span records, `HighlightSpan` strictly uses **line-relative `u32` byte offsets**,
//!    paired with a 64-bit `line_base: ByteOffset` on `LineHighlight`, eliminating global `u32` truncation above `4 GiB`;
//! 2. `SyntaxBackend::tokenize_line` explicitly takes the start-of-line lexer state `state_in: LexerState` and returns `state_out`,
//!    so edits to multiline block comments (`/* ... */`) or raw strings converge in `O(affected lines)` once `state_out` matches the next cached `state_in`.

use kode_buffer::{ByteOffset, DocumentRevision};

/// Line-relative syntax highlight span record (exact 12 bytes; offsets are relative to the owning `LineHighlight::line_base`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HighlightSpan {
    /// Inclusive start `UTF-8` byte offset relative to the current line start.
    pub start_byte: u32,
    /// Exclusive end `UTF-8` byte offset relative to the current line start.
    pub end_byte: u32,
    /// Token category slot mapped into the active theme's syntax palette.
    pub token_kind: u16,
    /// Additional style bitmask (e.g., italic comments, bold keywords, diagnostic underlines).
    pub flags: u16,
}

const _: () = assert!(size_of::<HighlightSpan>() == 12);

impl HighlightSpan {
    /// Constructs a line-relative syntax highlight span.
    #[must_use]
    pub const fn new(start_byte: u32, end_byte: u32, token_kind: u16, flags: u16) -> Self {
        Self {
            start_byte,
            end_byte,
            token_kind,
            flags,
        }
    }

    /// Returns `true` if the span satisfies the monotonic invariant `start_byte <= end_byte`.
    #[must_use]
    pub const fn is_valid_range(self) -> bool {
        self.start_byte <= self.end_byte
    }

    /// Returns the byte length of this span.
    #[must_use]
    pub const fn byte_len(self) -> u32 {
        self.end_byte.saturating_sub(self.start_byte)
    }

    /// Resolves the 32-bit line-relative span against the 64-bit `line_base` into a `16 GiB`-safe global document range.
    #[must_use]
    pub const fn to_document_range(
        self,
        line_base: ByteOffset,
    ) -> Option<(ByteOffset, ByteOffset)> {
        if !self.is_valid_range() {
            return None;
        }
        let Some(doc_start) = line_base.checked_add(self.start_byte as u64) else {
            return None;
        };
        let Some(doc_end) = line_base.checked_add(self.end_byte as u64) else {
            return None;
        };
        Some((doc_start, doc_end))
    }
}

/// Compact cross-line lexer automaton state token (e.g., nested block-comment depth or multiline string delimiter).
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct LexerState(pub u32);

impl LexerState {
    /// Standard initial lexer state at the start of line 0 (no unclosed multiline construct).
    pub const INITIAL: Self = Self(0);
}

/// Single-line syntax highlight snapshot pairing a 64-bit line base offset, entry/exit lexer states, and line-relative `HighlightSpan` records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineHighlight {
    /// 64-bit starting byte offset of this logical line in the document.
    pub line_base: ByteOffset,
    /// Document revision against which this line's highlights were produced.
    pub revision: DocumentRevision,
    /// Lexer state upon entering this line.
    pub state_in: LexerState,
    /// Lexer exit state after scanning this line (used to decide whether incremental re-highlighting converges).
    pub state_out: LexerState,
    /// Line-relative highlight spans ordered by ascending `start_byte`.
    pub spans: Vec<HighlightSpan>,
}

impl LineHighlight {
    /// Tokenizes a single line with the given `SyntaxBackend` and wraps the result in a `LineHighlight` anchored at `line_base`.
    #[must_use]
    pub fn tokenize_with<B: SyntaxBackend + ?Sized>(
        backend: &B,
        revision: DocumentRevision,
        line_base: ByteOffset,
        line: &str,
        state_in: LexerState,
    ) -> Self {
        let mut spans = Vec::new();
        let state_out = backend.tokenize_line(line, state_in, &mut spans);
        Self {
            line_base,
            revision,
            state_in,
            state_out,
            spans,
        }
    }

    /// Returns `true` if this line's exit state matches the next line's cached entry state (cross-line propagation has converged).
    #[must_use]
    pub const fn converges_into(&self, next_line_cached_state_in: LexerState) -> bool {
        self.state_out.0 == next_line_cached_state_in.0
    }
}

/// Open incremental syntax highlighting strategy contract (supports built-in zero-dependency state-machine lexers and optional external `TreeSitter` bridges).
pub trait SyntaxBackend: core::fmt::Debug + Send + Sync {
    /// Returns a stable language identifier (e.g., `"rust"`, `"toml"`, `"c"`).
    fn language_id(&self) -> &'static str;

    /// Scans a single `line` (without trailing line break) from `state_in`,
    /// writes line-relative `HighlightSpan` records into `out`, and returns the exit `LexerState`.
    fn tokenize_line(
        &self,
        line: &str,
        state_in: LexerState,
        out: &mut Vec<HighlightSpan>,
    ) -> LexerState;
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN_CODE: u16 = 1;
    const TOKEN_BLOCK_COMMENT: u16 = 2;
    const STATE_IN_BLOCK_COMMENT: LexerState = LexerState(1);

    /// Minimal stateful multiline `/* ... */` block-comment test lexer validating incremental state propagation and convergence.
    #[derive(Debug)]
    struct BlockCommentTestLexer;

    impl SyntaxBackend for BlockCommentTestLexer {
        fn language_id(&self) -> &'static str {
            "c-like-test"
        }

        fn tokenize_line(
            &self,
            line: &str,
            state_in: LexerState,
            out: &mut Vec<HighlightSpan>,
        ) -> LexerState {
            out.clear();
            let bytes = line.as_bytes();
            let len = bytes.len();
            let mut cursor = 0_usize;
            let mut in_comment = state_in == STATE_IN_BLOCK_COMMENT;

            while cursor < len {
                if in_comment {
                    let start = cursor;
                    if cursor + 2 <= len && bytes[cursor] == b'/' && bytes[cursor + 1] == b'*' {
                        cursor += 2;
                    }
                    let mut closed = false;
                    while cursor + 1 < len {
                        if bytes[cursor] == b'*' && bytes[cursor + 1] == b'/' {
                            cursor += 2;
                            closed = true;
                            break;
                        }
                        cursor += 1;
                    }
                    if !closed {
                        cursor = len;
                    }
                    out.push(HighlightSpan::new(
                        u32::try_from(start).unwrap(),
                        u32::try_from(cursor).unwrap(),
                        TOKEN_BLOCK_COMMENT,
                        0,
                    ));
                    if closed {
                        in_comment = false;
                    }
                } else {
                    let start = cursor;
                    while cursor + 1 < len && !(bytes[cursor] == b'/' && bytes[cursor + 1] == b'*')
                    {
                        cursor += 1;
                    }
                    let code_end = if cursor + 1 < len { cursor } else { len };
                    if code_end > start {
                        out.push(HighlightSpan::new(
                            u32::try_from(start).unwrap(),
                            u32::try_from(code_end).unwrap(),
                            TOKEN_CODE,
                            0,
                        ));
                    }
                    cursor = code_end;
                    if cursor < len {
                        in_comment = true;
                    }
                }
            }

            if in_comment {
                STATE_IN_BLOCK_COMMENT
            } else {
                LexerState::INITIAL
            }
        }
    }

    #[test]
    fn stateful_multiline_block_comment_converges_across_lines() {
        let lexer = BlockCommentTestLexer;
        let rev = DocumentRevision::new(1);

        let l0 = LineHighlight::tokenize_with(
            &lexer,
            rev,
            ByteOffset(0),
            "let a = 1; /* open",
            LexerState::INITIAL,
        );
        assert_eq!(l0.state_out, STATE_IN_BLOCK_COMMENT);
        assert_eq!(
            l0.spans,
            vec![
                HighlightSpan::new(0, 11, TOKEN_CODE, 0),
                HighlightSpan::new(11, 18, TOKEN_BLOCK_COMMENT, 0),
            ]
        );

        let l1 = LineHighlight::tokenize_with(
            &lexer,
            rev,
            ByteOffset(14),
            "  comment body",
            l0.state_out,
        );
        assert_eq!(l1.state_out, STATE_IN_BLOCK_COMMENT);
        assert_eq!(
            l1.spans,
            vec![HighlightSpan::new(0, 14, TOKEN_BLOCK_COMMENT, 0)]
        );

        let l2 = LineHighlight::tokenize_with(
            &lexer,
            rev,
            ByteOffset(29),
            "end */ let b = 2;",
            l1.state_out,
        );
        assert_eq!(l2.state_out, LexerState::INITIAL);
        assert_eq!(
            l2.spans,
            vec![
                HighlightSpan::new(0, 6, TOKEN_BLOCK_COMMENT, 0),
                HighlightSpan::new(6, 17, TOKEN_CODE, 0),
            ]
        );

        let l3 =
            LineHighlight::tokenize_with(&lexer, rev, ByteOffset(47), "let c = 3;", l2.state_out);
        assert_eq!(l3.state_out, LexerState::INITIAL);

        // Editing inside line 1 without closing `*/` immediately converges before line 2!
        let l1_edited = LineHighlight::tokenize_with(
            &lexer,
            DocumentRevision::new(2),
            ByteOffset(14),
            "  updated comment body",
            l0.state_out,
        );
        assert!(l1_edited.converges_into(l2.state_in));

        // Closing the comment early on line 1 diverges from `l2.state_in`, then re-tokenizing line 2 converges into `l3.state_in`!
        let l1_closed_early = LineHighlight::tokenize_with(
            &lexer,
            DocumentRevision::new(3),
            ByteOffset(14),
            "closed */ let x = 0;",
            l0.state_out,
        );
        assert!(!l1_closed_early.converges_into(l2.state_in));

        let l2_relexed = LineHighlight::tokenize_with(
            &lexer,
            DocumentRevision::new(3),
            ByteOffset(35),
            "let formerly_comment = 2;",
            l1_closed_early.state_out,
        );
        assert!(l2_relexed.converges_into(l3.state_in));
    }

    #[test]
    fn line_relative_highlight_span_resolves_above_4_gib_without_overflow() {
        let twelve_gib = ByteOffset(12 * 1024 * 1024 * 1024);
        let span = HighlightSpan::new(8, 24, TOKEN_CODE, 0);
        let (doc_start, doc_end) = span.to_document_range(twelve_gib).unwrap();
        assert_eq!(doc_start, ByteOffset(12 * 1024 * 1024 * 1024 + 8));
        assert_eq!(doc_end, ByteOffset(12 * 1024 * 1024 * 1024 + 24));
        assert_eq!(span.byte_len(), 16);
    }
}
