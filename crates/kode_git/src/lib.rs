// @author kongweiguang

//! Domain contract for synchronized side-by-side virtualized Git diffs, 64-bit hunk headers (`DiffHunkHeader`), and dual optimistic concurrency checks for repository and buffer revisions.
//!
//! Design constraints:
//! 1. Before applying any `Stage Hunk` / `Revert Hunk` patch transaction, both `RepositoryRevision` and the target buffer's `DocumentRevision` must be verified:
//!    if an external terminal ran `git add`/checkout or the user edited the buffer after computing the diff, stale patches are rejected with structured
//!    `DiffError::StaleRevision` or `DiffError::StaleDocumentRevision` so we never silently corrupt the working tree or overwrite unsaved edits;
//! 2. Hunk line numbers use `u64` throughout to stay consistent with untruncated line counts in `kode_buffer`.

use core::fmt;

pub use kode_buffer::DocumentRevision;

/// Git diff display layout mode (`#[non_exhaustive]` reserves room for future three-way merge conflict views).
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiffDisplayMode {
    /// Two panes sharing vertical virtual scroll offset with alignment gaps.
    SideBySide,
    /// Single pane interleaving added and removed lines inline.
    Inline,
}

/// Monotonically increasing combined snapshot revision for repository index and working tree.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RepositoryRevision(u64);

impl RepositoryRevision {
    /// Baseline revision from the initial repository scan.
    pub const INITIAL: Self = Self(0);

    /// Constructs a repository snapshot revision from a 64-bit sequence number.
    #[must_use]
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    /// Returns the underlying 64-bit revision number.
    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }

    /// Advances to the revision for the next index or working-tree change; returns `None` at `u64::MAX`.
    #[must_use]
    pub const fn next(self) -> Option<Self> {
        match self.0.checked_add(1) {
            Some(next_rev) => Some(Self(next_rev)),
            None => None,
        }
    }
}

/// Stable identity for a single diff hunk within a snapshot.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HunkId(u64);

impl HunkId {
    /// Constructs a hunk ID from a 64-bit integer (`0` is reserved as the unassigned sentinel).
    #[must_use]
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    /// Returns the underlying 64-bit identifier.
    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }

    /// Returns `true` if this is a non-zero defined hunk identifier.
    #[must_use]
    pub const fn is_defined(self) -> bool {
        self.0 != 0
    }
}

/// Error model for Git diff parsing and hunk patch application.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffError {
    /// Repository snapshot owning the hunk is stale; recompute the diff before staging or reverting.
    StaleRevision {
        /// Expected repository revision captured when the UI produced the hunk action.
        expected: RepositoryRevision,
        /// Current actual revision of the repository index and working tree.
        actual: RepositoryRevision,
    },
    /// Target editor buffer was modified after the diff was computed; refuse to apply a stale hunk to a diverged document.
    StaleDocumentRevision {
        /// Target document revision bound when this hunk was computed.
        expected: DocumentRevision,
        /// Current actual revision of the target document buffer.
        actual: DocumentRevision,
    },
    /// Patch context does not match the target file contents due to a concurrent edit conflict.
    Conflict {
        /// Identifier of the conflicting hunk.
        hunk: HunkId,
    },
    /// Target file contains binary content and cannot be patched via text hunk transactions.
    BinaryFile,
}

impl fmt::Display for DiffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::StaleRevision { expected, actual } => {
                write!(
                    f,
                    "stale repository revision {} (current repository revision is {})",
                    expected.raw(),
                    actual.raw()
                )
            }
            Self::StaleDocumentRevision { expected, actual } => {
                write!(
                    f,
                    "stale target document revision {} (current document revision is {})",
                    expected.raw(),
                    actual.raw()
                )
            }
            Self::Conflict { hunk } => {
                write!(
                    f,
                    "diff hunk {} conflicts with current index or working tree lines",
                    hunk.raw()
                )
            }
            Self::BinaryFile => {
                f.write_str("binary file cannot be staged or reverted via text hunk transactions")
            }
        }
    }
}

impl core::error::Error for DiffError {}

/// Unified diff hunk header snapshot (corresponds to `@@ -old_start,old_lines +new_start,new_lines @@`, with private fields).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffHunkHeader {
    id: HunkId,
    old_start: u64,
    old_lines: u64,
    new_start: u64,
    new_lines: u64,
}

impl DiffHunkHeader {
    /// Constructs a hunk header with 64-bit line ranges (defaults `HunkId` to `0`; bind a snapshot-unique ID via `with_id`).
    #[must_use]
    pub const fn new(old_start: u64, old_lines: u64, new_start: u64, new_lines: u64) -> Self {
        Self {
            id: HunkId::new(0),
            old_start,
            old_lines,
            new_start,
            new_lines,
        }
    }

    /// Binds a stable snapshot-scoped `HunkId` by value.
    #[must_use]
    pub const fn with_id(mut self, id: HunkId) -> Self {
        self.id = id;
        self
    }

    /// Returns the hunk identifier.
    #[must_use]
    pub const fn id(&self) -> HunkId {
        self.id
    }

    /// Returns the old-side starting line number (1-based; may be `0` for pure insertions into an empty file).
    #[must_use]
    pub const fn old_start(&self) -> u64 {
        self.old_start
    }

    /// Returns the number of lines covered on the old side.
    #[must_use]
    pub const fn old_lines(&self) -> u64 {
        self.old_lines
    }

    /// Returns the new-side starting line number (1-based; may be `0` when deleting an entire file).
    #[must_use]
    pub const fn new_start(&self) -> u64 {
        self.new_start
    }

    /// Returns the number of lines covered on the new side.
    #[must_use]
    pub const fn new_lines(&self) -> u64 {
        self.new_lines
    }

    /// Validates both repository and target document optimistic concurrency locks on patch commit so stale UI views cannot alter a changed Git index or overwrite newer buffer edits.
    pub const fn validate_apply(
        expected_repo: RepositoryRevision,
        actual_repo: RepositoryRevision,
        expected_doc: DocumentRevision,
        actual_doc: DocumentRevision,
    ) -> Result<(), DiffError> {
        if expected_repo.raw() != actual_repo.raw() {
            return Err(DiffError::StaleRevision {
                expected: expected_repo,
                actual: actual_repo,
            });
        }
        if expected_doc.raw() != actual_doc.raw() {
            return Err(DiffError::StaleDocumentRevision {
                expected: expected_doc,
                actual: actual_doc,
            });
        }
        Ok(())
    }

    /// Jointly validates repository revision, target document revision, and hunk non-emptiness (both sides having `0` lines is treated as a degenerate conflict hunk).
    pub const fn validate_hunk_apply(
        &self,
        expected_repo: RepositoryRevision,
        actual_repo: RepositoryRevision,
        expected_doc: DocumentRevision,
        actual_doc: DocumentRevision,
    ) -> Result<(), DiffError> {
        if let Err(err) = Self::validate_apply(expected_repo, actual_repo, expected_doc, actual_doc)
        {
            return Err(err);
        }
        if self.old_lines == 0 && self.new_lines == 0 {
            return Err(DiffError::Conflict { hunk: self.id });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_hunk_header_preserves_64_bit_ranges_and_guards_stale_repo_and_doc_revisions() {
        let repo_rev1 = RepositoryRevision::new(10);
        let repo_rev2 = repo_rev1.next().unwrap();
        let doc_rev1 = DocumentRevision::new(42);
        let doc_rev2 = doc_rev1.next().unwrap();
        let hunk =
            DiffHunkHeader::new(5_000_000_000, 12, 5_000_000_004, 18).with_id(HunkId::new(3));

        assert!(hunk.id().is_defined());
        assert_eq!(hunk.old_start(), 5_000_000_000);
        assert_eq!(hunk.old_lines(), 12);
        assert_eq!(hunk.new_start(), 5_000_000_004);
        assert_eq!(hunk.new_lines(), 18);

        assert_eq!(
            DiffHunkHeader::validate_apply(repo_rev1, repo_rev1, doc_rev1, doc_rev1),
            Ok(())
        );
        assert_eq!(
            hunk.validate_hunk_apply(repo_rev1, repo_rev1, doc_rev1, doc_rev1),
            Ok(())
        );

        assert_eq!(
            DiffHunkHeader::validate_apply(repo_rev1, repo_rev2, doc_rev1, doc_rev1),
            Err(DiffError::StaleRevision {
                expected: repo_rev1,
                actual: repo_rev2,
            })
        );
        assert_eq!(
            hunk.validate_hunk_apply(repo_rev1, repo_rev2, doc_rev1, doc_rev1),
            Err(DiffError::StaleRevision {
                expected: repo_rev1,
                actual: repo_rev2,
            })
        );

        let stale_doc_err = DiffError::StaleDocumentRevision {
            expected: doc_rev1,
            actual: doc_rev2,
        };
        assert_eq!(
            DiffHunkHeader::validate_apply(repo_rev1, repo_rev1, doc_rev1, doc_rev2),
            Err(stale_doc_err)
        );
        assert_eq!(
            hunk.validate_hunk_apply(repo_rev1, repo_rev1, doc_rev1, doc_rev2),
            Err(stale_doc_err)
        );
        assert!(stale_doc_err.to_string().contains("document revision"));
    }

    #[test]
    fn degenerate_hunk_and_error_formatting_are_structured() {
        let repo_rev = RepositoryRevision::new(1);
        let doc_rev = DocumentRevision::new(1);
        let empty_hunk = DiffHunkHeader::new(1, 0, 1, 0).with_id(HunkId::new(99));
        let err = empty_hunk.validate_hunk_apply(repo_rev, repo_rev, doc_rev, doc_rev);
        assert_eq!(
            err,
            Err(DiffError::Conflict {
                hunk: HunkId::new(99),
            })
        );
        assert!(DiffError::BinaryFile.to_string().contains("binary"));
    }
}
