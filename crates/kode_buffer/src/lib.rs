// @author kongweiguang

//! Zero-UI dual-mode document storage contract kernel: regular source files use `PieceTable` `B-Tree` (`< 32 MiB`),
//! while huge logs or data files switch automatically to read-only paged `mmap` + sparse block index (`32 MiB` to `16 GiB`).
//!
//! Design constraints:
//! 1. Uses 64-bit `ByteOffset(u64)` throughout for document coordinates, eliminating 32-bit truncation/overflow on `> 4 GiB` files;
//! 2. `PieceSummary` explicitly tracks leading `LF` and trailing `CR` state so that when `CRLF` (`\r\n`) is split across two adjacent Pieces,
//!    merged line-break counts and max line byte lengths in `B-Tree` internal nodes strictly satisfy monoid associativity.

mod selection;
mod summary;

use core::fmt;

pub use selection::CursorSelection;
pub use summary::PieceSummary;

/// File byte threshold where storage switches automatically from in-memory `PieceTable` to read-only paged `mmap` (exact `32 MiB`).
pub const MMAP_STRATEGY_THRESHOLD_BYTES: u64 = 32 * 1024 * 1024;

/// 64-bit document `UTF-8` byte offset (supports `16 GiB` and larger files without narrowing on 32-bit hosts).
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ByteOffset(pub u64);

impl ByteOffset {
    /// Zero byte offset at the start of a document.
    pub const ZERO: Self = Self(0);

    /// Shifts the byte offset forward with overflow checking.
    #[must_use]
    pub const fn checked_add(self, delta: u64) -> Option<Self> {
        match self.0.checked_add(delta) {
            Some(sum) => Some(Self(sum)),
            None => None,
        }
    }

    /// Shifts the byte offset backward with underflow checking.
    #[must_use]
    pub const fn checked_sub(self, delta: u64) -> Option<Self> {
        match self.0.checked_sub(delta) {
            Some(diff) => Some(Self(diff)),
            None => None,
        }
    }

    /// Computes the unsigned byte distance to another offset.
    #[must_use]
    pub const fn abs_diff(self, other: Self) -> u64 {
        self.0.abs_diff(other.0)
    }
}

impl fmt::Display for ByteOffset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Persistent identifier for an open document instance (shared across splits viewing the same underlying buffer).
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DocumentId(u64);

impl DocumentId {
    /// Constructs a document ID from a 64-bit integer (`0` is reserved as the undefined sentinel).
    #[must_use]
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    /// Returns the underlying 64-bit document number.
    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }

    /// Returns `true` if this is a non-zero defined document identifier.
    #[must_use]
    pub const fn is_defined(self) -> bool {
        self.0 != 0
    }
}

/// Monotonically increasing 64-bit document revision (rejects stale background syntax highlighting or async search patches and prevents wrap-around ABA).
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DocumentRevision(u64);

impl DocumentRevision {
    /// Baseline revision when a document is first loaded.
    pub const INITIAL: Self = Self(0);

    /// Constructs a document revision from the given 64-bit sequence number.
    #[must_use]
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    /// Returns the underlying 64-bit revision number.
    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }

    /// Produces the revision for the next edit commit; returns `None` at `u64::MAX` instead of wrapping silently.
    #[must_use]
    pub const fn next(self) -> Option<Self> {
        match self.0.checked_add(1) {
            Some(next_rev) => Some(Self(next_rev)),
            None => None,
        }
    }
}

/// Underlying document storage strategy (Strategy Pattern; `#[non_exhaustive]` reserves room for future remote virtual streams).
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BufferStrategy {
    /// Regular files under `32 MiB`: immutable original buffer + append buffer backed by a `PieceTable` `B-Tree`.
    InMemoryPieceTable,
    /// Huge files at or above `32 MiB`: segmented read-only `mmap` views layered with a sparse block index and write-patch overlay.
    PagedReadOnlyMmap,
}

impl BufferStrategy {
    /// Selects the storage strategy at the exact `32 MiB` boundary (`32 MiB - 1` uses in-memory `PieceTable`; `32 MiB` and above uses paged `mmap`).
    #[must_use]
    pub const fn select_for_file_size(file_bytes: u64) -> Self {
        if file_bytes >= MMAP_STRATEGY_THRESHOLD_BYTES {
            Self::PagedReadOnlyMmap
        } else {
            Self::InMemoryPieceTable
        }
    }
}

/// Error enum for document buffer bounds, revision, and encoding invariant checks.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BufferError {
    /// Selection or edit offset exceeds the current document snapshot's total byte length.
    SelectionOutOfBounds {
        /// Out-of-bounds input offset.
        offset: ByteOffset,
        /// Maximum valid byte offset in the current document (total byte length).
        doc_len: ByteOffset,
    },
    /// Byte offset lands inside a multi-byte `UTF-8` sequence instead of on a scalar boundary.
    InvalidUtf8Boundary {
        /// Invalid split offset.
        offset: ByteOffset,
    },
    /// Transaction base revision lags behind the buffer's current revision.
    StaleRevision {
        /// Document revision expected by the caller.
        expected: DocumentRevision,
        /// Current actual revision of the buffer.
        actual: DocumentRevision,
    },
    /// 64-bit byte offset arithmetic overflow.
    OffsetOverflow,
}

impl fmt::Display for BufferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::SelectionOutOfBounds { offset, doc_len } => {
                write!(
                    f,
                    "cursor selection byte offset {offset} exceeds document byte length {doc_len}"
                )
            }
            Self::InvalidUtf8Boundary { offset } => {
                write!(
                    f,
                    "byte offset {offset} does not lie on a valid UTF-8 character boundary"
                )
            }
            Self::StaleRevision { expected, actual } => {
                write!(
                    f,
                    "stale document revision {} (current revision is {})",
                    expected.raw(),
                    actual.raw()
                )
            }
            Self::OffsetOverflow => f.write_str("64-bit document byte offset arithmetic overflow"),
        }
    }
}

impl core::error::Error for BufferError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffer_strategy_switches_at_exact_32_mib_boundary() {
        assert_eq!(
            BufferStrategy::select_for_file_size(0),
            BufferStrategy::InMemoryPieceTable
        );
        assert_eq!(
            BufferStrategy::select_for_file_size(MMAP_STRATEGY_THRESHOLD_BYTES - 1),
            BufferStrategy::InMemoryPieceTable
        );
        assert_eq!(
            BufferStrategy::select_for_file_size(MMAP_STRATEGY_THRESHOLD_BYTES),
            BufferStrategy::PagedReadOnlyMmap
        );
        assert_eq!(
            BufferStrategy::select_for_file_size(MMAP_STRATEGY_THRESHOLD_BYTES + 1),
            BufferStrategy::PagedReadOnlyMmap
        );
    }

    #[test]
    fn revision_and_document_id_invariants_hold() {
        let r0 = DocumentRevision::INITIAL;
        let r1 = r0.next().unwrap();
        assert_eq!(r1.raw(), 1);
        assert_eq!(DocumentRevision::new(u64::MAX).next(), None);
        assert!(!DocumentId::default().is_defined());
        assert!(DocumentId::new(9).is_defined());
    }
}
