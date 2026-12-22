<!-- @author kongweiguang -->
# Contributing to Kode

Kode follows the same SOLID / Open-Closed Principle, zero-bloat dependency discipline, and compiler-enforced static gates as [KPUI](https://github.com/kongweiguang/kpui).

## 1. Local Sibling-Checkout Setup

Kode path-depends on `../kpui/crates/kpui` and `../kpui/crates/kpui_test`. Clone both repositories side by side and check out the compatible `KPUI_COMPAT_REF` declared in [`.github/workflows/ci.yml`](./.github/workflows/ci.yml):

```powershell
git clone https://github.com/kongweiguang/kpui.git
git clone https://github.com/kongweiguang/kode.git
cd kode
cargo run -p kode
```

## 5. License

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in Kode by you shall be licensed under the [GNU General Public License v3.0 or later](./LICENSE) (`GPL-3.0-or-later`), without any additional terms or conditions.

Requires **Rust 1.95+** (`edition = "2024"`).

## 2. Layering & Feature Isolation Rules

- **`kode_buffer` stays 100% UI-free**: Never add `kpui` or any GUI crate to `crates/kode_buffer/Cargo.toml`. Text storage, 64-bit `ByteOffset` math, and `PieceSummary` accounting must compile and test standalone in milliseconds.
- **Domain libraries avoid platform/GPU backends**: Library crates (`kode_core`, `kode_editor`, `kode_terminal`, `kode_git`, `kode_preview`) enable only the minimal `kpui` widget-family features they consume (`kit`, `dock`, `data`, `canvas`). Only the composition root `apps/kode/Cargo.toml` enables `desktop`, `gpu`, `text-native`, and `ext`.
- **Headless testing**: Use `kpui_test` via `[dev-dependencies]` for deterministic headless component verification.

## 3. Coding, API Evolution & Safety Guardrails

- **File & function size**: Keep every `.rs` file `<= 500` lines and every function `<= 80` lines; never introduce legacy `mod.rs` files (use Rust 2024 `foo.rs` + `foo/bar.rs` layout).
- **Zero-panic library code**: Never use `.unwrap()`, `.expect()`, `todo!()`, `unimplemented!()`, `dbg!()`, `println!()`, or `eprintln!()` in library crates. Return structured `#[non_exhaustive]` domain error enums implementing `Display` and `core::error::Error`.
- **Cross-boundary evolution**: Evolving configurations and snapshots (`WorkbenchSettings`, `TerminalSnapshotMeta`, `GridDelta`, `DiffHunkHeader`) must keep fields private and expose `new()`, consuming `with_*` builders, and idiomatic `C-GETTER` accessors (`field()`, `is_*()`, `has_*()`). Max 1 `bool` parameter per function (`max-fn-params-bools = 1`).
- **Narrow `unsafe` exceptions**: Workspace default is `unsafe_code = "deny"`. Native OS `unsafe` FFI is prohibited outside two designated Milestone M4 Windows adapter boundaries:
  1. `kode_buffer::mmap_win32` — Win32 `CreateFileMappingW` / `MapViewOfFile` read-only paging.
  2. `kode_terminal::conpty_win32` — Win32 `CreatePseudoConsole` and anonymous pipe lifecycle.
  Every `unsafe` block in those modules must satisfy `unsafe_op_in_unsafe_fn = "forbid"` and carry a tight `// SAFETY:` invariant proof (`undocumented_unsafe_blocks = "deny"`).
- **Documentation & Attribution**: Retain `@author kongweiguang` at the top of maintained files. Write all Rust source and doc comments in English, documenting design rationale, invariants, and trade-offs on all public/core items.
- **GPLv3-Compatible Dependencies**: Only add dependencies whose licenses are compatible with `GPL-3.0-or-later` (`MIT`, `Apache-2.0`, `BSD-*`, `Zlib`, `MPL-2.0`, or `GPL-3.0-or-later`). Do not add `GPL-2.0-only` or proprietary dependencies.

## 4. Pre-PR Verification Gate

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo check -p kode --features inspect --locked
cargo test --workspace --locked
$env:RUSTDOCFLAGS = "-Dwarnings"; cargo doc --workspace --no-deps --locked
cargo run -p kode
```

## 5. License

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in Kode by you shall be licensed under the [GNU General Public License v3.0 or later](./LICENSE) (`GPL-3.0-or-later`), without any additional terms or conditions.
