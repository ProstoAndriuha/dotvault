use std::path::{Path, PathBuf};

/// A well-known developer or AI-agent config location for `dotvault discover`.
///
/// Contributors can add new tools (Zed, Neovim, Windsurf, Warp, Ghostty, AWS, k9s, etc.)
/// right here!
#[derive(Debug, Clone, Copy)]
pub struct ConfigPreset {
    pub tool: &'static str,
    pub category: &'static str,
    pub path: &'static str,
    pub sensitive: bool,
}

pub const PRESETS: &[ConfigPreset] = &[
    // AI Agents & MCP
    ConfigPreset {
        tool: "Claude Code",
        category: "ai-agent",
        path: "~/.claude/settings.json",
        sensitive: true,
    },
    ConfigPreset {
        tool: "Claude Desktop / MCP",
        category: "ai-agent",
        path: "~/.claude.json",
        sensitive: true,
    },
    ConfigPreset {
        tool: "Cursor MCP",
        category: "ai-agent",
        path: "~/.cursor/mcp.json",
        sensitive: true,
    },
    ConfigPreset {
        tool: "OpenAI Codex",
        category: "ai-agent",
        path: "~/.codex/config.toml",
        sensitive: true,
    },
    ConfigPreset {
        tool: "Gemini CLI",
        category: "ai-agent",
        path: "~/.gemini/settings.json",
        sensitive: true,
    },
    // Security & SSH
    ConfigPreset {
        tool: "SSH Config",
        category: "ssh",
        path: "~/.ssh/config",
        sensitive: true,
    },
    // Git & GitHub
    ConfigPreset {
        tool: "Git Config",
        category: "git",
        path: "~/.gitconfig",
        sensitive: false,
    },
    ConfigPreset {
        tool: "GitHub CLI",
        category: "git",
        path: "~/.config/gh/config.yml",
        sensitive: false,
    },
    // Shell
    ConfigPreset {
        tool: "Zsh",
        category: "shell",
        path: "~/.zshrc",
        sensitive: false,
    },
    ConfigPreset {
        tool: "Bash",
        category: "shell",
        path: "~/.bashrc",
        sensitive: false,
    },
    // Project local env files
    ConfigPreset {
        tool: "Project .env",
        category: "env",
        path: ".env",
        sensitive: true,
    },
    ConfigPreset {
        tool: "Project .env.local",
        category: "env",
        path: ".env.local",
        sensitive: true,
    },
];

#[derive(Debug, Clone)]
pub struct DiscoveredConfig {
    pub preset: ConfigPreset,
    pub resolved_path: PathBuf,
}

/// Discover which well-known developer & AI-agent config files exist on this machine.
pub fn discover_configs(home_dir: Option<&Path>, cwd: &Path) -> Vec<DiscoveredConfig> {
    let mut found = Vec::new();
    for preset in PRESETS {
        let resolved = if let Some(rest) = preset.path.strip_prefix("~/") {
            let Some(home) = home_dir else {
                continue;
            };
            home.join(rest)
        } else {
            cwd.join(preset.path)
        };

        if resolved.is_file() {
            found.push(DiscoveredConfig {
                preset: *preset,
                resolved_path: resolved,
            });
        }
    }
    found
}
