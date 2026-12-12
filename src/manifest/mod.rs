use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Top-level `dotvault.toml` stored inside the Git-synced vault directory.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub version: u32,
    /// Public `age1...` X25519 recipient key (safe to commit to Git).
    pub recipient: String,
    /// Currently active profile name (e.g. `default`, `work`, `personal`).
    pub active_profile: String,
    /// Map of profile name -> list of tracked files.
    #[serde(default)]
    pub profiles: BTreeMap<String, Profile>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Profile {
    #[serde(default)]
    pub entries: Vec<TrackedEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackedEntry {
    /// Portable target path on the host machine (uses `~/` for home directory).
    pub target: String,
    /// Relative path inside `<vault>/files/<profile>/...` (ends in `.age` when encrypted).
    pub vault_rel: String,
    /// Whether this entry is encrypted with `age`.
    pub encrypted: bool,
}

impl Manifest {
    pub fn new(recipient: String, active_profile: String) -> Self {
        let mut profiles = BTreeMap::new();
        profiles.insert(active_profile.clone(), Profile::default());
        Self {
            version: 1,
            recipient,
            active_profile,
            profiles,
        }
    }

    pub fn load(path: &Path) -> Result<Self> {
        let raw = fs::read_to_string(path).with_context(|| {
            format!(
                "Vault manifest not found at {} (run `dotvault init` first)",
                path.display()
            )
        })?;
        let manifest: Manifest = toml::from_str(&raw)
            .with_context(|| format!("Invalid dotvault.toml at {}", path.display()))?;
        Ok(manifest)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let rendered = toml::to_string_pretty(self)?;
        fs::write(path, rendered)
            .with_context(|| format!("Failed to write manifest to {}", path.display()))?;
        Ok(())
    }

    pub fn active_entries(&self) -> &[TrackedEntry] {
        self.profiles
            .get(&self.active_profile)
            .map(|p| p.entries.as_slice())
            .unwrap_or(&[])
    }
}

/// Convert an absolute path into a portable `~/` path when it lives under `home_dir`.
pub fn to_portable_path(path: &Path, home_dir: Option<&Path>) -> String {
    if let Some(home) = home_dir {
        if let Ok(rel) = path.strip_prefix(home) {
            return format!("~/{}", rel.to_string_lossy().replace('\\', "/"));
        }
    }
    path.to_string_lossy().replace('\\', "/")
}

/// Expand a portable `~/` path into an absolute host path.
pub fn expand_portable_path(portable: &str, home_dir: Option<&Path>) -> PathBuf {
    if let Some(rest) = portable.strip_prefix("~/") {
        if let Some(home) = home_dir {
            return home.join(rest);
        }
    }
    PathBuf::from(portable)
}

/// Derive a clean relative storage key inside the vault from a portable path.
pub fn vault_rel_for(profile: &str, portable_target: &str, encrypted: bool) -> String {
    let cleaned = portable_target
        .trim_start_matches("~/")
        .trim_start_matches('/')
        .replace("..", "_");
    let suffix = if encrypted { ".age" } else { "" };
    format!("files/{profile}/{cleaned}{suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_and_expands_portable_home_paths() {
        let home = Path::new("/home/alice");
        let abs = Path::new("/home/alice/.cursor/mcp.json");
        let portable = to_portable_path(abs, Some(home));
        assert_eq!(portable, "~/.cursor/mcp.json");
        assert_eq!(expand_portable_path(&portable, Some(home)), abs);
        assert_eq!(
            vault_rel_for("work", &portable, true),
            "files/work/.cursor/mcp.json.age"
        );
    }
}
