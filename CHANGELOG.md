# Changelog

## [0.1.0] - 2026-12-13

### Added
- Pure-Rust `age` X25519 key generation, encryption, and in-memory decryption (`src/crypto/`).
- Portable `~/` manifest (`dotvault.toml`) with multi-profile support (`work`, `personal`, custom profiles).
- Git-style CLI: `init`, `discover`, `add`, `status`, `diff` (with `--redact`), `apply` (with timestamped backups & `0600` permissions), `profile`, and `sync`.
- Built-in discovery presets for Claude Code, Cursor MCP, OpenAI Codex, Gemini CLI, SSH, Git, GitHub CLI, Zsh/Bash, and `.env` files.
