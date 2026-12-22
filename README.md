<!-- @author kongweiguang -->
# Kode

**Ultra-fast, lightweight, zero-WebView native desktop code editor & workbench platform in Rust & KPUI.**

**基于 Rust + KPUI 的超轻量高性能原生编辑器工作台平台（秒级冷启动、GB 级文件浏览编辑、内置 ConPTY 分屏终端、并排 Git Diff 与零 WebView 即时预览）。**

[![License](https://img.shields.io/badge/license-MIT%2FApache--2.0-blue.svg)](./LICENSE-MIT)
[![Powered by KPUI](https://img.shields.io/badge/engine-KPUI-6366f1.svg)](https://github.com/kongweiguang/kpui)

---

## Engineering Targets

- **Instant Cold Start**: `< 100 ms` to interactive first frame via Direct3D 11 AOT `.cso` shaders and lazy `512x512` glyph atlases.
- **Tiny Footprint**: `< 50 MB` resident RAM with a 100,000-line source file open; single compact native executable (`<= 3.5 MB`).
- **Gigabyte-Scale Documents (`kode_buffer`)**: Hybrid **Piece Table B-Tree** (`< 32 MiB`) + **Paged Read-Only `mmap` with Sparse Line Index** (`32 MiB – 16 GiB`), multi-cursor transactions, and reversible Memento Undo/Redo.
- **240 Hz Typing & Scrolling (`kode_editor`)**: Optimistic byte-offset span shifting keeps keystrokes completely decoupled from background syntax analysis.
- **Built-in Developer Suite**: Native Windows **ConPTY** terminal with 12-byte `TermCell` frame-paced damage (`kode_terminal`), synchronized side-by-side word-level **Git Diff** & commit graph (`kode_git`), zero-WebView streaming **Markdown / CSV / SVG** previews (`kode_preview`), and direct **VS Code theme JSONC** compatibility (`kode_core`).

## Open-Closed Architecture

Kode extends [KPUI](https://github.com/kongweiguang/kpui) strictly through its public extension contracts (`ComponentDriver`, `CanvasPainter`, `kpui_dock`, `kpui_data`, `kpui_ext`) without modifying KPUI kernel internals.

- **Architecture Overview**: [ARCHITECTURE.md](./ARCHITECTURE.md)
- **Contributing Guidelines**: [CONTRIBUTING.md](./CONTRIBUTING.md)

## License

Dual-licensed under [MIT](./LICENSE-MIT) or [Apache-2.0](./LICENSE-APACHE).
