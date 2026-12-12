# Security Policy

## Supported Versions

| Version | Supported |
| ------- | --------- |
| 0.1.x   | Yes       |

## Cryptographic & Storage Model

- `dotvault` uses pure-Rust [`age`](https://age-encryption.org/) (X25519 + ChaCha20-Poly1305 AEAD).
- Private keys are stored outside the Git vault (`~/.config/dotvault/key.txt`, mode `0600`) and ignored by the vault's `.gitignore`.
- `dotvault diff` decrypts vaulted files **in memory** — plaintext is never written to temporary files on disk.
- `dotvault apply` restores encrypted files with strict `0600` permissions on Unix.

## Reporting a Vulnerability

Please report security issues privately via [GitHub Security Advisories](https://github.com/ProstoAndriuha/dotvault/security/advisories/new) rather than opening a public issue.
