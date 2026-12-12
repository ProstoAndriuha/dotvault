use anyhow::Result;
use clap::{Parser, Subcommand};
use dotvault::manifest::Manifest;
use dotvault::presets::discover_configs;
use dotvault::vault::{
    add_file, apply_profile, diff_entries, init_vault, status, switch_profile, sync_git, VaultPaths,
};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "dotvault",
    version,
    about = "Local Git-style encrypted manager & synchronizer for .env, SSH, dotfiles, and AI-agent configs (age)",
    long_about = "Encrypts .env, SSH configs, dotfiles, and AI-agent profiles (Claude Code, Cursor, Codex, MCP) with a local `age` key so you can safely version, diff, switch profiles, and sync via Git."
)]
struct Cli {
    /// Override vault directory (default: ~/.dotvault or $DOTVAULT_DIR)
    #[arg(long, global = true, env = "DOTVAULT_DIR")]
    vault: Option<PathBuf>,

    /// Override local age private key path (default: ~/.config/dotvault/key.txt or $DOTVAULT_KEY)
    #[arg(long, global = true, env = "DOTVAULT_KEY")]
    key: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize a local Git-backed vault and generate an `age` X25519 keypair
    Init {
        /// Initial profile name (e.g. default, personal, work)
        #[arg(long, default_value = "default")]
        profile: String,
    },

    /// Track and snapshot a config or .env file into the vault (encrypted by default)
    Add {
        /// Path to the file to track
        file: PathBuf,

        /// Store under a specific profile instead of the active profile
        #[arg(long)]
        profile: Option<String>,

        /// Store file in plaintext instead of age-encrypted (for non-secret dotfiles)
        #[arg(long)]
        plain: bool,
    },

    /// Show Git-style sync status for all tracked files in the active profile
    Status,

    /// Decrypt vaulted files in memory and show unified diffs against local files
    Diff {
        /// Optional path substring filter
        filter: Option<String>,

        /// Redact secret values in diff output (safe for screen sharing / CI logs)
        #[arg(long)]
        redact: bool,
    },

    /// Decrypt and apply all tracked files for the active profile onto this machine
    Apply {
        /// Preview changes without writing to disk
        #[arg(long)]
        dry_run: bool,

        /// Skip creating `.bak.<timestamp>` backups before overwriting local files
        #[arg(long)]
        no_backup: bool,
    },

    /// Show or switch the active profile (e.g. `dotvault profile work`)
    Profile {
        /// Profile name to switch to (creates it if new)
        name: Option<String>,
    },

    /// Discover existing AI-agent (Claude Code, Cursor, Codex, MCP), SSH, Git, and .env configs on this machine
    Discover,

    /// Commit encrypted vault changes to Git (and optionally pull/push)
    Sync {
        /// Commit message
        #[arg(short, long, default_value = "chore(dotvault): sync encrypted configs")]
        message: String,

        /// Run `git pull --rebase` before committing
        #[arg(long)]
        pull: bool,

        /// Push encrypted commits to the configured Git remote
        #[arg(long)]
        push: bool,
    },
}

fn resolve_paths(cli: &Cli) -> VaultPaths {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);

    let vault_dir = cli.vault.clone().unwrap_or_else(|| {
        home.as_ref()
            .map(|h| h.join(".dotvault"))
            .unwrap_or_else(|| PathBuf::from(".dotvault"))
    });

    let key_path = cli.key.clone().unwrap_or_else(|| {
        home.as_ref()
            .map(|h| h.join(".config/dotvault/key.txt"))
            .unwrap_or_else(|| PathBuf::from("dotvault-key.txt"))
    });

    VaultPaths {
        vault_dir,
        key_path,
        home_dir: home,
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let paths = resolve_paths(&cli);

    match cli.command {
        Commands::Init { profile } => {
            let recipient = init_vault(&paths, &profile)?;
            println!("✓ Initialized dotvault at {}", paths.vault_dir.display());
            println!("  Active profile: {profile}");
            println!("  Public key:     {recipient}");
            println!(
                "  Private key:    {} (mode 0600 — back this up securely, never commit it!)",
                paths.key_path.display()
            );
        }

        Commands::Add {
            file,
            profile,
            plain,
        } => {
            let entry = add_file(&paths, &file, profile.as_deref(), plain)?;
            let mode = if entry.encrypted {
                "age-encrypted"
            } else {
                "plaintext"
            };
            println!("✓ Tracked {} -> {} [{mode}]", entry.target, entry.vault_rel);
        }

        Commands::Status => {
            let (active, items) = status(&paths)?;
            println!("Profile: {active}  (vault: {})", paths.vault_dir.display());
            if items.is_empty() {
                println!(
                    "  No tracked files yet. Run `dotvault discover` or `dotvault add <file>`."
                );
            } else {
                for item in items {
                    let mode = if item.encrypted { "enc  " } else { "plain" };
                    println!("  [{:<13}] ({mode}) {}", item.state.label(), item.target);
                }
            }
        }

        Commands::Diff { filter, redact } => {
            let diffs = diff_entries(&paths, filter.as_deref(), redact)?;
            if diffs.is_empty() {
                println!("✓ No differences between vault and local files.");
            } else {
                for (_, rendered) in diffs {
                    print!("{rendered}");
                }
            }
        }

        Commands::Apply { dry_run, no_backup } => {
            let applied = apply_profile(&paths, dry_run, !no_backup)?;
            if applied.is_empty() {
                println!("✓ All files already match the active profile.");
            } else {
                let verb = if dry_run { "Would apply" } else { "Applied" };
                for target in applied {
                    println!("  {verb}: {target}");
                }
            }
        }

        Commands::Profile { name } => match name {
            Some(new_name) => {
                switch_profile(&paths, &new_name)?;
                println!("✓ Switched active profile to `{new_name}`");
                println!("  Run `dotvault apply` to materialize this profile onto disk.");
            }
            None => {
                let manifest = Manifest::load(&paths.manifest_path())?;
                println!("Profiles:");
                for (pname, prof) in &manifest.profiles {
                    let marker = if pname == &manifest.active_profile {
                        "*"
                    } else {
                        " "
                    };
                    println!("  {marker} {pname} ({} file(s))", prof.entries.len());
                }
            }
        },

        Commands::Discover => {
            let cwd = std::env::current_dir()?;
            let found = discover_configs(paths.home_dir.as_deref(), &cwd);
            if found.is_empty() {
                println!("No well-known developer or AI-agent configs found in this environment.");
            } else {
                println!("Discovered configs ready to track:");
                for item in found {
                    let sec = if item.preset.sensitive {
                        "encrypt"
                    } else {
                        "plain/enc"
                    };
                    println!(
                        "  [{:<8}] {:<22} {}  ({sec})",
                        item.preset.category, item.preset.tool, item.preset.path
                    );
                }
                println!("\nRun `dotvault add <path>` to encrypt and track any of these.");
            }
        }

        Commands::Sync {
            message,
            pull,
            push,
        } => {
            let summary = sync_git(&paths, &message, pull, push)?;
            println!("✓ {summary}");
        }
    }

    Ok(())
}
