<!-- @author kongweiguang -->
# Contributing to Kode

Kode follows the exact same SOLID / Open-Closed Principle, zero-bloat dependency rules, and strict Clippy / Rustdoc gates as [KPUI](https://github.com/kongweiguang/kpui).

## Pre-PR Verification

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo doc --workspace --no-deps
```
