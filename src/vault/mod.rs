use crate::crypto::{
    decrypt_bytes, encrypt_bytes, generate_identity, load_identity, write_private_file,
};
use crate::diff::unified_diff;
use crate::manifest::{
    expand_portable_path, to_portable_path, vault_rel_for, Manifest, TrackedEntry,
};
use anyhow::{anyhow, Context, Result};
use chrono::Utc;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Paths defining a `dotvault` workspace.
#[derive(Debug, Clone)]
pub struct VaultPaths {
    pub vault_dir: PathBuf,
    pub key_path: PathBuf,
    pub home_dir: Option<PathBuf>,
}

impl VaultPaths {
    pub fn manifest_path(&self) -> PathBuf {
        self.vault_dir.join("dotvault.toml")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryState {
    Clean,
    Modified,
    MissingLocal,
    MissingVault,
}

impl EntryState {
    pub fn label(&self) -> &'static str {
        match self {
            EntryState::Clean => "clean",
            EntryState::Modified => "modified",
            EntryState::MissingLocal => "missing-local",
            EntryState::MissingVault => "missing-vault",
        }
    }
}

#[derive(Debug, Clone)]
pub struct StatusItem {
    pub target: String,
    pub encrypted: bool,
    pub state: EntryState,
}

/// Initialize a new local Git-backed vault and generate an `age` X25519 keypair.
pub fn init_vault(paths: &VaultPaths, profile: &str) -> Result<String> {
    fs::create_dir_all(&paths.vault_dir)
        .with_context(|| format!("Failed to create vault dir {}", paths.vault_dir.display()))?;

    let recipient = if paths.key_path.is_file() {
        let id = load_identity(&paths.key_path)?;
        id.to_public().to_string()
    } else {
        generate_identity(&paths.key_path)?
    };

    let manifest_path = paths.manifest_path();
    if !manifest_path.is_file() {
        let manifest = Manifest::new(recipient.clone(), profile.to_string());
        manifest.save(&manifest_path)?;
    }

    // Ensure plaintext keys or temporary files can never be committed to the vault repo
    let gitignore_path = paths.vault_dir.join(".gitignore");
    if !gitignore_path.is_file() {
        fs::write(
            &gitignore_path,
            "# Never commit private age keys or backups into the vault\nkey.txt\n*.key\n*.bak\n.DS_Store\n",
        )?;
    }

    // Initialize git repository inside vault_dir if not already a git repo
    if !paths.vault_dir.join(".git").exists() {
        let _ = Command::new("git")
            .arg("-C")
            .arg(&paths.vault_dir)
            .args(["init", "-b", "main"])
            .output();
    }

    Ok(recipient)
}

/// Track and snapshot (encrypting by default) a file into the vault under `profile` (or active profile).
pub fn add_file(
    paths: &VaultPaths,
    source_path: &Path,
    profile_override: Option<&str>,
    plain: bool,
) -> Result<TrackedEntry> {
    let mut manifest = Manifest::load(&paths.manifest_path())?;
    let abs_source = fs::canonicalize(source_path)
        .with_context(|| format!("File not found: {}", source_path.display()))?;

    if !abs_source.is_file() {
        return Err(anyhow!("{} is not a regular file", abs_source.display()));
    }

    let profile_name = profile_override
        .unwrap_or(&manifest.active_profile)
        .to_string();
    let portable = to_portable_path(&abs_source, paths.home_dir.as_deref());
    let encrypted = !plain;
    let vault_rel = vault_rel_for(&profile_name, &portable, encrypted);
    let vault_file = paths.vault_dir.join(&vault_rel);

    if let Some(parent) = vault_file.parent() {
        fs::create_dir_all(parent)?;
    }

    let raw_bytes = fs::read(&abs_source)?;
    let stored_bytes = if encrypted {
        encrypt_bytes(&raw_bytes, &manifest.recipient)?
    } else {
        raw_bytes
    };
    fs::write(&vault_file, stored_bytes)?;

    let entry = TrackedEntry {
        target: portable.clone(),
        vault_rel,
        encrypted,
    };

    let profile = manifest.profiles.entry(profile_name).or_default();
    if let Some(existing) = profile.entries.iter_mut().find(|e| e.target == portable) {
        *existing = entry.clone();
    } else {
        profile.entries.push(entry.clone());
    }

    manifest.save(&paths.manifest_path())?;
    Ok(entry)
}

/// Compute Git-style status for every tracked file in the active profile.
pub fn status(paths: &VaultPaths) -> Result<(String, Vec<StatusItem>)> {
    let manifest = Manifest::load(&paths.manifest_path())?;
    let identity = load_identity(&paths.key_path)?;
    let mut items = Vec::new();

    for entry in manifest.active_entries() {
        let local_path = expand_portable_path(&entry.target, paths.home_dir.as_deref());
        let vault_path = paths.vault_dir.join(&entry.vault_rel);

        let state = if !vault_path.is_file() {
            EntryState::MissingVault
        } else if !local_path.is_file() {
            EntryState::MissingLocal
        } else {
            let vault_plain = read_vault_plaintext(&vault_path, entry.encrypted, &identity)?;
            let local_bytes = fs::read(&local_path)?;
            if vault_plain == local_bytes {
                EntryState::Clean
            } else {
                EntryState::Modified
            }
        };

        items.push(StatusItem {
            target: entry.target.clone(),
            encrypted: entry.encrypted,
            state,
        });
    }

    Ok((manifest.active_profile, items))
}

/// Generate unified diffs (in-memory decryption!) between vaulted and local files.
pub fn diff_entries(
    paths: &VaultPaths,
    filter: Option<&str>,
    redact: bool,
) -> Result<Vec<(String, String)>> {
    let manifest = Manifest::load(&paths.manifest_path())?;
    let identity = load_identity(&paths.key_path)?;
    let mut diffs = Vec::new();

    for entry in manifest.active_entries() {
        if let Some(f) = filter {
            if !entry.target.contains(f) {
                continue;
            }
        }
        let local_path = expand_portable_path(&entry.target, paths.home_dir.as_deref());
        let vault_path = paths.vault_dir.join(&entry.vault_rel);
        if !vault_path.is_file() {
            continue;
        }
        let vault_plain = read_vault_plaintext(&vault_path, entry.encrypted, &identity)?;
        let local_bytes = if local_path.is_file() {
            fs::read(&local_path)?
        } else {
            Vec::new()
        };

        let vault_text = String::from_utf8_lossy(&vault_plain);
        let local_text = String::from_utf8_lossy(&local_bytes);
        let rendered = unified_diff(&entry.target, &vault_text, &local_text, redact);
        if !rendered.is_empty() {
            diffs.push((entry.target.clone(), rendered));
        }
    }

    Ok(diffs)
}

/// Materialize (decrypt & write) all tracked files in the active profile onto the local machine.
pub fn apply_profile(paths: &VaultPaths, dry_run: bool, backup: bool) -> Result<Vec<String>> {
    let manifest = Manifest::load(&paths.manifest_path())?;
    let identity = load_identity(&paths.key_path)?;
    let mut applied = Vec::new();

    for entry in manifest.active_entries() {
        let local_path = expand_portable_path(&entry.target, paths.home_dir.as_deref());
        let vault_path = paths.vault_dir.join(&entry.vault_rel);
        let vault_plain = read_vault_plaintext(&vault_path, entry.encrypted, &identity)?;

        let unchanged = local_path.is_file()
            && fs::read(&local_path)
                .map(|b| b == vault_plain)
                .unwrap_or(false);
        if unchanged {
            continue;
        }

        if !dry_run {
            if backup && local_path.is_file() {
                let ts = Utc::now().format("%Y%m%d%H%M%S");
                let backup_path = PathBuf::from(format!("{}.bak.{ts}", local_path.display()));
                let _ = fs::copy(&local_path, &backup_path);
            }
            if entry.encrypted {
                write_private_file(&local_path, &vault_plain)?;
            } else {
                if let Some(parent) = local_path.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::write(&local_path, &vault_plain)?;
            }
        }
        applied.push(entry.target.clone());
    }

    Ok(applied)
}

/// Switch the active profile (creating it if it doesn't exist yet).
pub fn switch_profile(paths: &VaultPaths, name: &str) -> Result<()> {
    let mut manifest = Manifest::load(&paths.manifest_path())?;
    manifest.profiles.entry(name.to_string()).or_default();
    manifest.active_profile = name.to_string();
    manifest.save(&paths.manifest_path())?;
    Ok(())
}

/// Commit encrypted vault changes to Git (and optionally pull/push).
pub fn sync_git(paths: &VaultPaths, message: &str, pull: bool, push: bool) -> Result<String> {
    if pull {
        run_git(&paths.vault_dir, &["pull", "--rebase"])?;
    }
    run_git(&paths.vault_dir, &["add", "."])?;
    let status_out = run_git(&paths.vault_dir, &["status", "--porcelain"])?;
    let mut summary = if status_out.trim().is_empty() {
        "Vault already up to date (nothing to commit).".to_string()
    } else {
        run_git(&paths.vault_dir, &["commit", "-m", message])?;
        format!("Committed encrypted vault changes: \"{message}\"")
    };

    if push {
        run_git(&paths.vault_dir, &["push"])?;
        summary.push_str(" & pushed to remote.");
    }
    Ok(summary)
}

fn read_vault_plaintext(
    vault_path: &Path,
    encrypted: bool,
    identity: &age::x25519::Identity,
) -> Result<Vec<u8>> {
    let raw = fs::read(vault_path)
        .with_context(|| format!("Failed to read vault file {}", vault_path.display()))?;
    if encrypted {
        decrypt_bytes(&raw, identity)
    } else {
        Ok(raw)
    }
}

fn run_git(dir: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .with_context(|| format!("Failed to execute `git {}`", args.join(" ")))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!("`git {}` failed: {}", args.join(" "), err.trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
