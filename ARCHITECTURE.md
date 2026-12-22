<!-- @author kongweiguang -->
# Kode Architecture

Kode is structured into six orthogonal domain crates assembled by the `apps/kode` desktop composition root on top of the **KPUI** UI engine:

```text
                                 [apps/kode]
                  (Desktop / D3D11 GPU / Native Text Root)
                                      │
       ┌──────────────┬───────────────┼───────────────┬──────────────┐
       ▼              ▼               ▼               ▼              ▼
 [kode_editor] [kode_terminal]   [kode_git]    [kode_preview]  [kode_core]
       │              │               │               │              │
       ▼              └───────────────┴───────┬───────┴──────────────┘
 [kode_buffer]                                ▼
 (100% UI-Free:                 [kpui Public Extension Seams]
  PieceTable + mmap)            (Kit / Dock / Data / Canvas)
```

- `kode_core`: Persistent workspace/panel identities (`WorkspaceId`, `PanelId`), validated `WorkbenchSettings`, chord command routing, and Kode-specific theme token adaptation layered over `kpui_kit`.
- `kode_buffer`: 100% UI-independent dual-mode text storage (`InMemoryPieceTable` below `32 MiB`, `PagedReadOnlyMmap` from `32 MiB` to `16 GiB`), 64-bit `ByteOffset` & `DocumentRevision`, `CRLF`-coalescing `PieceSummary` monoid with exact 64-bit (`u64`) line-length tracking (`first_line_bytes`, `last_line_bytes`, `max_line_bytes`), and validated `CursorSelection`.
- `kode_editor`: High-refresh virtualized code editor contracts pairing 12-byte line-relative `HighlightSpan` records with 64-bit `LineHighlight` bases and a stateful incremental `SyntaxBackend` (`LexerState`).
- `kode_terminal`: Worker-owned VT parser and mutable grid publishing frame-paced immutable `GridDelta` snapshots (`TerminalRevision`, `TerminalSnapshotMeta`) of exact 16-byte `TermCell` records to the UI thread, isolating high-throughput shell output from UI responsiveness.
- `kode_git`: 64-bit `DiffHunkHeader` models with dual `RepositoryRevision` and target `DocumentRevision` optimistic concurrency validation (`DiffError::StaleRevision`, `DiffError::StaleDocumentRevision`), synchronized side-by-side / inline diff modes, and `kpui_canvas` commit topology rendering.
- `kode_preview`: Zero-WebView native preview contracts with strict memory ceilings (`MAX_PREVIEW_IMAGE_PIXELS`, `MAX_CSV_CELL_BYTES`) and stateful `RFC-4180` quote-aware CSV record chunk scanning across `64 KiB` sparse checkpoints (`CsvQuoteState`, `CsvRecordScan`, `scan_csv_record_chunk`, `scan_csv_record_end`).
- `apps/kode`: Desktop composition root enabling platform/GPU/native-text backends plus optional `--features inspect` forwarding (`kpui/inspect`) for live diagnostic inspection.
