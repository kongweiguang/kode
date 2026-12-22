<!-- @author kongweiguang -->
# Kode Architecture

Kode is structured into six orthogonal domain crates mounted onto the **KPUI** UI engine:

```text
                        [apps/kode]
                             │
   ┌────────────┬────────────┼────────────┬────────────┐
   ▼            ▼            ▼            ▼            ▼
[kode_editor] [kode_terminal] [kode_git] [kode_preview] [kode_core]
   │            │            │            │            │
   ▼            └────────────┴─────┬──────┴────────────┘
[kode_buffer]                      ▼
 (PieceTable + mmap)     [kpui (Dock / Data / Canvas / Base / Kernel)]
```

- `kode_core`: Workspace state, chord command registry, and zero-`serde` VS Code `.json` theme adapter.
- `kode_buffer`: Dual-mode text storage (`PieceTable` B-Tree + paged `mmap`), sorted non-overlapping `SelectionSet`, and Memento `EditTransaction` undo stack.
- `kode_editor`: High-refresh virtualized code viewport, gutter, code folding, minimap, and pluggable `SyntaxBackend` Strategy seam.
- `kode_terminal`: Native ConPTY host, zero-allocation VT parser, and 12-byte `TermCell` ring grid with dirty-row bitsets.
- `kode_git`: Dual-pane virtualized side-by-side / inline word-level diff, hunk staging transactions, and `kpui_canvas` commit graph.
- `kode_preview`: Native Markdown block virtual stream, million-row CSV/TSV grid (via `kpui_data`), and vector/image viewer.
