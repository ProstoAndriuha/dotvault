use age::secrecy::ExposeSecret;
use age::x25519;
use anyhow::{anyhow, Context, Result};
use std::fs;
use std::io::{Read, Write};
use std::path::Path;

/// Generate a fresh `age` X25519 identity and write it to `key_path` with `0600` permissions on Unix.
/// Returns the public recipient string (`age1...`).
pub fn generate_identity(key_path: &Path) -> Result<String> {
    if let Some(parent) = key_path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create key directory {}", parent.display()))?;
    }

    let identity = x25519::Identity::generate();
    let recipient = identity.to_public().to_string();
    let secret = identity.to_string();

    let content = format!(
        "# dotvault age identity — KEEP THIS FILE PRIVATE (never commit to Git)\n# public key: {recipient}\n{}\n",
        secret.expose_secret()
    );

    write_private_file(key_path, content.as_bytes())?;
    Ok(recipient)
}

/// Load an `age` X25519 identity from `key_path`.
pub fn load_identity(key_path: &Path) -> Result<x25519::Identity> {
    let raw = fs::read_to_string(key_path).with_context(|| {
        format!(
            "Failed to read age identity at {} (run `dotvault init` first)",
            key_path.display()
        )
    })?;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        return trimmed
            .parse::<x25519::Identity>()
            .map_err(|e| anyhow!("Invalid age identity in {}: {e}", key_path.display()));
    }

    Err(anyhow!("No age identity found in {}", key_path.display()))
}

/// Encrypt arbitrary bytes to an `age1...` X25519 recipient string.
pub fn encrypt_bytes(plaintext: &[u8], recipient_str: &str) -> Result<Vec<u8>> {
    let recipient: x25519::Recipient = recipient_str
        .trim()
        .parse()
        .map_err(|e| anyhow!("Invalid age recipient `{recipient_str}`: {e}"))?;

    let encryptor =
        age::Encryptor::with_recipients(std::iter::once(&recipient as &dyn age::Recipient))
            .map_err(|e| anyhow!("Failed to initialize age encryptor: {e}"))?;

    let mut encrypted = Vec::new();
    let mut writer = encryptor
        .wrap_output(&mut encrypted)
        .context("Failed to create age encryption stream")?;
    writer.write_all(plaintext)?;
    writer.finish()?;
    Ok(encrypted)
}

/// Decrypt `age`-encrypted bytes using the provided X25519 identity.
pub fn decrypt_bytes(ciphertext: &[u8], identity: &x25519::Identity) -> Result<Vec<u8>> {
    let decryptor = age::Decryptor::new(ciphertext)
        .map_err(|e| anyhow!("Failed to parse age ciphertext: {e}"))?;

    let mut reader = decryptor
        .decrypt(std::iter::once(identity as &dyn age::Identity))
        .map_err(|e| anyhow!("Failed to decrypt with local age key: {e}"))?;

    let mut decrypted = Vec::new();
    reader.read_to_end(&mut decrypted)?;
    Ok(decrypted)
}

/// Write a file with strict `0600` permissions on Unix systems.
pub fn write_private_file(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, bytes).with_context(|| format!("Failed to write file {}", path.display()))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn roundtrips_age_encryption_and_decryption() {
        let dir = tempdir().unwrap();
        let key_path = dir.path().join("key.txt");
        let recipient = generate_identity(&key_path).unwrap();
        assert!(recipient.starts_with("age1"));

        let secret_data = b"OPENAI_API_KEY=sk-test-secret\nDB_PASS=hunter2\n";
        let ciphertext = encrypt_bytes(secret_data, &recipient).unwrap();
        assert_ne!(ciphertext, secret_data);

        let identity = load_identity(&key_path).unwrap();
        let decrypted = decrypt_bytes(&ciphertext, &identity).unwrap();
        assert_eq!(decrypted, secret_data);
    }
}
