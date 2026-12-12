# Roadmap

## v0.2 — Key Rotation & Multi-Recipient Teams
- [ ] `dotvault rotate-key` to re-encrypt all vault entries with a fresh `age` keypair
- [ ] Multiple `age` recipients (e.g. laptop + desktop + hardware YubiKey / SSH key)
- [ ] Interactive `dotvault discover --add` picker

## v0.3 — Hooks & Distribution
- [ ] Pre-apply / post-apply hooks per profile (e.g. reload tmux/shell/MCP daemon)
- [ ] Homebrew formula & crates.io release
- [ ] Optional passphrase-encrypted key export (`dotvault key export`)
