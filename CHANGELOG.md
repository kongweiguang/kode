<!-- @author kongweiguang -->
# Changelog

All notable changes to **Kode** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to Cargo's `0.minor.patch` Semantic Versioning conventions.

## [0.1.0] - Unreleased (Architectural Contract Baseline)

> **Milestone Scope Note**: `0.1.0` establishes Kode's seven-package workspace topology, compiler-enforced safety and style guardrails, and unit-tested domain contracts ahead of Milestone M4 (`WP-22..WP-27`), which executes once the sibling [KPUI](https://github.com/kongweiguang/kpui) UI engine completes M0–M3 and M5 framework acceptance.

### Verified Domain Contracts & Workspace Infrastructure
- **Workspace & CI Governance**:
  - Seven-package workspace (`apps/kode` composition root + `kode_core`, `kode_buffer`, `kode_editor`, `kode_terminal`, `kode_git`, `kode_preview`) with explicit `rust-version = "1.95"` inheritance across all members.
  - Composition-root feature isolation: `kode_buffer` carries zero UI dependencies; domain library crates select only minimal `kpui` widget-family contracts (`kit`, `dock`, `data`, `canvas`); `apps/kode` enables desktop/GPU runtime backends (`desktop`, `gpu`, `text-native`, `kit`, `dock`, `data`, `canvas`, `ext`) and exposes optional `inspect = ["kpui/inspect"]` forwarding.
  - Strict workspace lint baseline (`unsafe_code = "deny"`, `unsafe_op_in_unsafe_fn = "forbid"`, `undocumented_unsafe_blocks = "deny"`, `unwrap_used`/`expect_used`, `fn_params_excessive_bools`, `too_many_lines`, `print_stdout`/`print_stderr`, and `RUSTDOCFLAGS="-Dwarnings"`), pinned commit-SHA `KPUI_COMPAT_REF` sibling CI checkout with `--locked` verification gates, and full `MIT OR Apache-2.0` licensing texts.
- **`kode_core`**:
  - `WorkspaceId` and `PanelId` persistent identity wrappers.
  - Encapsulated `WorkbenchSettings` builder with `validate() -> Result<(), SettingsError>` rejecting non-finite (`NaN` / infinite), non-positive font sizes and zero tab widths.
- **`kode_buffer`**:
  - 64-bit `ByteOffset(u64)`, `DocumentId`, `DocumentRevision`, and `#[non_exhaustive] BufferStrategy` (`InMemoryPieceTable` below `32 MiB`, `PagedReadOnlyMmap` at or above `32 MiB`) supporting `16 GiB` documents without `u32` truncation.
  - Associative `PieceSummary` monoid (`bytes`, `utf16_units`, `line_breaks`, 64-bit `first_line_bytes` / `last_line_bytes` / `max_line_bytes`, `starts_with_lf`, `ends_with_cr`) with exact cross-piece `CRLF` (`\r` + `\n`) line-break coalescing and zero `u32::MAX` saturation on `> 4 GiB` logical lines.
  - Validated `CursorSelection` and `#[non_exhaustive] BufferError`.
- **`kode_editor`**:
  - Line-relative 12-byte `HighlightSpan` (`start_byte: u32`, `end_byte: u32`, `token_kind: u16`, `flags: u16`) paired with 64-bit `LineHighlight` (`line_base: ByteOffset`) preventing `> 4 GiB` highlight offset overflow.
  - Stateful incremental `SyntaxBackend` contract (`LexerState` input/output transitions for multiline comments and literals).
- **`kode_terminal`**:
  - Exact 16-byte `#[repr(C)] TermCell` ABI separating 32-bit foreground/background RGBA channels, 16-bit glyph attributes, and 16-bit hyperlink/cluster tags.
  - `TerminalRevision`, `TerminalSnapshotMeta`, and `GridDelta` codifying worker-owned mutable grid parsing and frame-paced immutable delta publication to the UI thread.
- **`kode_git`**:
  - `RepositoryRevision`, re-exported `DocumentRevision`, `HunkId`, `#[non_exhaustive] DiffDisplayMode`, `#[non_exhaustive] DiffError` (`StaleRevision`, `StaleDocumentRevision`, `Conflict`, `BinaryFile`), and encapsulated 64-bit `DiffHunkHeader` with `validate_apply` / `validate_hunk_apply` dual-revision optimistic concurrency checking.
- **`kode_preview`**:
  - `#[non_exhaustive] PreviewKind`, bounded resource ceilings (`MAX_PREVIEW_IMAGE_PIXELS`, `MAX_CSV_CELL_BYTES`), `PreviewError`, and a stateful `RFC-4180` quote-aware CSV record scanner (`CsvQuoteState`, `CsvRecordScan`, `scan_csv_record_chunk`, `scan_csv_record_end`) continuing across `64 KiB` sparse checkpoints.

### Planned for Milestone M4 (`WP-22..WP-27`, Pending KPUI Framework Acceptance)
- Full `PieceTable` B-Tree mutations, undo/redo Memento tree, and Win32 `CreateFileMappingW` paged read-only `mmap` adapter (`kode_buffer::mmap_win32`).
- Mounted `EditorDriver` (`ComponentDriver`), viewport line emission, folding, minimap, and multi-cursor editing (`kode_editor`).
- Workspace file explorer virtual projection and streaming search (`kode_core` + `apps/kode`).
- Win32 `CreatePseudoConsole` ConPTY session worker and VT parser (`kode_terminal::conpty_win32`).
- Live Git index patch execution, commit graph `CanvasPainter`, Markdown block stream, and interactive CSV/image viewers (`kode_git`, `kode_preview`, `apps/kode`).
