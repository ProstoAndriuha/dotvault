# dotvault

[![CI](https://github.com/ProstoAndriuha/dotvault/actions/workflows/ci.yml/badge.svg)](https://github.com/ProstoAndriuha/dotvault/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-emerald.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.82%2B-orange.svg)](https://www.rust-lang.org)

**Local Git-style encrypted manager & synchronizer for `.env` files, SSH configs, dotfiles, and AI-agent profiles (Claude Code, Cursor, Codex, MCP) — powered by pure-Rust `age` encryption.**

Every developer has a growing zoo of `.env`, `~/.ssh/config`, `~/.claude/settings.json`, `~/.cursor/mcp.json`, `~/.codex/config.toml`, and dotfiles across laptops — and pushing them to Git is terrifying because of embedded secrets. `dotvault` gives you a single zero-dependency binary with a familiar Git workflow:

- **Encrypt-by-default (`age` X25519 + ChaCha20-Poly1305)**: Private key stays in `~/.config/dotvault/key.txt` (`0600`) and never enters Git.
- **In-memory decrypted `diff` with `--redact`**: Review exact line-by-line changes without writing plaintext to temp files, and mask secret values when screen sharing.
- **Instant profile switching (`work` / `personal` / `client-a`)**: Switch your entire `.env` + SSH + AI-agent MCP setup in one command (`dotvault profile work && dotvault apply`).
- **Auto-discovery (`dotvault discover`)**: Finds Claude Code, Cursor MCP, Codex, Gemini CLI, SSH, Git, Shell, and `.env` configs on your machine automatically.
- **Safe backups & `0600` permissions**: Automatically backs up overwritten files and writes restored secrets with strict Unix permissions.

---

## 30-Second Quickstart

### Install

```bash
cargo install dotvault-cli
# or from Git:
cargo install --git https://github.com/ProstoAndriuha/dotvault
```

### Workflow

```bash
# 1. Initialize a local Git-backed vault and generate your local age keypair
dotvault init --profile work

# 2. Discover AI-agent, SSH, Git, and .env configs on this machine
dotvault discover

# 3. Encrypt and track sensitive configs (or pass --plain for non-secret dotfiles)
dotvault add ~/.cursor/mcp.json
dotvault add ~/.claude/settings.json
dotvault add ~/.ssh/config
dotvault add ~/.gitconfig --plain

# 4. Check status & inspect in-memory decrypted diff (with optional secret redaction)
dotvault status
dotvault diff --redact

# 5. Switch profiles (work <-> personal) and materialize onto disk
dotvault profile personal
dotvault add ~/.cursor/mcp.json
dotvault profile work
dotvault apply

# 6. Commit & push encrypted vault to any private or public Git repo
dotvault sync --push -m "sync work AI-agent and SSH configs"
```

---

## Commands

| Command | Description |
| --- | --- |
| `dotvault init [--profile <name>]` | Create vault repo (`~/.dotvault`), `.gitignore`, and local `age` key (`~/.config/dotvault/key.txt`) |
| `dotvault discover` | Scan well-known AI-agent (Claude Code, Cursor, Codex, MCP), SSH, Git, Shell, and `.env` paths |
| `dotvault add <file> [--profile <name>] [--plain]` | Encrypt (default) or copy a file into the vault with portable `~/` path mapping |
| `dotvault status` | Show Git-style sync status (`clean`, `modified`, `missing-local`) for active profile |
| `dotvault diff [filter] [--redact]` | Decrypt in memory and print unified diffs against local files |
| `dotvault apply [--dry-run] [--no-backup]` | Materialize active profile onto disk with `0600` permissions for secrets |
| `dotvault profile [name]` | List profiles or switch active profile |
| `dotvault sync [--pull] [--push] [-m <msg>]` | Commit encrypted vault changes to Git |

---

## Architecture & Contributing

`dotvault` is modular so contributors can easily add new AI-agent / developer tool presets (`src/presets/mod.rs`), encryption backends (`src/crypto/mod.rs`), or diff/export helpers (`src/diff/mod.rs`).

See [CONTRIBUTING.md](CONTRIBUTING.md) to get started!

## License

MIT — see [LICENSE](LICENSE).
