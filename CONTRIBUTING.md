# Contributing to dotvault

Contributions are welcome!

## Local Setup

```bash
git clone https://github.com/ProstoAndriuha/dotvault.git
cd dotvault

cargo test --all-targets
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
```

## Great First Contributions

- **Add a new config preset (`src/presets/mod.rs`)**: Add paths for Zed, Windsurf, Neovim, Ghostty, Warp, AWS CLI, `kubectl`, `k9s`, etc. to `PRESETS`.
- **Add new secret-redaction patterns (`src/diff/mod.rs`)**: Improve `--redact` coverage for TOML/JSON/YAML/dotenv formats.
- **Improve cross-platform path handling (`src/manifest/mod.rs`)**: Add tests for Windows/macOS/XDG config directories.

Please link related issues (`Closes #...`), include tests, and ensure `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` pass.
