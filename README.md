<!-- @author kongweiguang -->
# Kode

**Ultra-fast, lightweight, zero-WebView native desktop code editor & workbench platform in Rust & KPUI.**

**基于 Rust + KPUI 的超轻量高性能原生编辑器工作台平台（面向秒级冷启动、GB 级文件浏览编辑、内置 ConPTY 分屏终端、并排 Git Diff 与零 WebView 即时预览设计）。**

[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](./LICENSE)
[![Powered by KPUI](https://img.shields.io/badge/engine-KPUI-6366f1.svg)](https://github.com/kongweiguang/kpui)

---

## Implementation Status (`v0.1.0` Contract Baseline)

Kode is developed as the flagship external consumer of [KPUI](https://github.com/kongweiguang/kpui). Per the ecosystem roadmap, KPUI core milestones (M0–M3 & M5) land and pass deterministic headless verification first; Kode's full interactive workbench implementation lands in **Milestone M4 (`WP-22..WP-27`)**.

| Subsystem | Crate | Verified Today (`v0.1.0` Baseline) | Planned M4 Runtime Delivery |
|---|---|---|---|
| **Workspace Core** | `kode_core` | `WorkspaceId`, `PanelId`, validated `WorkbenchSettings` & `SettingsError` | Chord command registry, workspace persistence, theme token adapter (`WP-24b`, `WP-27`) |
| **Document Buffer** | `kode_buffer` | UI-free 64-bit `ByteOffset`, `32 MiB` `BufferStrategy`, associative `CRLF`-safe `PieceSummary` (`u64` line lengths), validated `CursorSelection` | `PieceTable` B-Tree edits, Memento undo stack, Win32 paged `mmap` (`WP-22`) |
| **Code Editor** | `kode_editor` | Line-relative `HighlightSpan` + 64-bit `LineHighlight`, stateful incremental `SyntaxBackend` (`LexerState`) | `EditorDriver` (`ComponentDriver`), gutter, folding, multi-cursor, minimap (`WP-23`) |
| **Native Terminal** | `kode_terminal` | Exact 16-byte `TermCell`, `TerminalRevision`, immutable `GridDelta` & `TerminalSnapshotMeta` | Win32 `ConPTY` process worker, chunk-safe VT parser, scrollback ring (`WP-25`) |
| **Git Integration** | `kode_git` | `RepositoryRevision` + `DocumentRevision`, `HunkId`, 64-bit `DiffHunkHeader` dual stale-revision guard, `DiffError` | Synchronized side-by-side / inline diff viewport, hunk staging, commit graph (`WP-26b`) |
| **Native Previews** | `kode_preview` | `PreviewKind`, `MAX_PREVIEW_IMAGE_PIXELS` / `MAX_CSV_CELL_BYTES` bounds, stateful `RFC-4180` chunked CSV scanner (`CsvQuoteState`) | Streaming Markdown blocks, `kpui_data` million-row CSV grid, SVG/image pan-zoom (`WP-26b`) |
| **Desktop App** | `apps/kode` | Composition-root feature wiring (`--features inspect` forwarding), validated startup configuration & window descriptor | Multi-panel `kpui_dock` workbench assembly, crash recovery & size/latency gates (`WP-27`) |

---

## Sibling-Checkout Workspace Topology & Quickstart

During pre-`1.0` co-development, `kode` references `kpui` via a sibling relative path (`../kpui/crates/kpui`) so cross-crate extension contracts can be verified atomically without forcing premature registry publication. CI pins the compatible `kongweiguang/kpui` revision via `KPUI_COMPAT_REF` in [`.github/workflows/ci.yml`](./.github/workflows/ci.yml).

```text
parent-dir/
├── kpui/          # git clone https://github.com/kongweiguang/kpui.git
└── kode/          # git clone https://github.com/kongweiguang/kode.git
```

Run the composition-root bootstrap binary and unit test suite from `kode/` (requires **Rust 1.95+**):

```powershell
cargo run -p kode
cargo run -p kode --features inspect
cargo test --workspace --locked
```

---

## Engineering Acceptance Targets (M4 Gate Thresholds)

The following metrics are M4 release-gate targets enforced once the full desktop runtime is assembled:

- **Cold Start Target**: `< 100 ms` to interactive first frame via Direct3D 11 AOT `.cso` shaders and lazy `512x512` glyph atlases.
- **Memory & Binary Target**: `< 50 MB` working set with a 100,000-line source file open; single stripped Windows x64 executable `<= 3.5 MB`.
- **Gigabyte-Scale Documents (`kode_buffer`)**: Hybrid `PieceTable` B-Tree (`< 32 MiB`) + paged read-only `mmap` with sparse line index (`32 MiB` – `16 GiB`).
- **240 Hz Typing & Terminal Isolation**: Line-local optimistic highlight shifting (`kode_editor`) and worker-owned 16-byte `TermCell` grid publishing frame-paced immutable `GridDelta` snapshots (`kode_terminal`).

---

## Safety & Open-Closed Architecture

- **100% Public Extension Seams**: Kode extends KPUI exclusively through public contracts (`ComponentDriver`, `LayoutAlgorithm`, `CanvasPainter`, `kpui_dock`, `kpui_data`, `kpui_canvas`, `kpui_ext`) without modifying `kpui_kernel`.
- **Strict `unsafe` Isolation**: The workspace enforces `unsafe_code = "deny"` globally. When Milestone M4 native OS adapters land, `unsafe` FFI is restricted exclusively to two audited Windows boundary modules — `kode_buffer::mmap_win32` (read-only file mapping) and `kode_terminal::conpty_win32` (`ConPTY` pipes/handles) — under `unsafe_op_in_unsafe_fn = "forbid"` and `undocumented_unsafe_blocks = "deny"`.

- **Architecture Overview**: [ARCHITECTURE.md](./ARCHITECTURE.md)
- **Changelog**: [CHANGELOG.md](./CHANGELOG.md)
- **Contributing Guidelines**: [CONTRIBUTING.md](./CONTRIBUTING.md)

## License

Licensed under the [GNU General Public License v3.0 or later](./LICENSE) (GPL-3.0-or-later).
