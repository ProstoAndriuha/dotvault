use regex::Regex;
use similar::{ChangeTag, TextDiff};
use std::sync::OnceLock;

fn secret_value_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"(?i)((?:api[_-]?key|secret|token|password|passwd|auth|bearer|credential)[A-Za-z0-9_-]*["']?\s*[:=]\s*["']?)([^\s"',;}]+)"#,
        )
        .unwrap()
    })
}

/// Mask secret values in text lines when `--redact` is requested.
pub fn redact_secrets(text: &str) -> String {
    secret_value_regex()
        .replace_all(text, "${1}<REDACTED>")
        .into_owned()
}

/// Render a clean Git-style unified diff between `vault_text` (old) and `local_text` (new).
pub fn unified_diff(label: &str, vault_text: &str, local_text: &str, redact: bool) -> String {
    let old = if redact {
        redact_secrets(vault_text)
    } else {
        vault_text.to_string()
    };
    let new = if redact {
        redact_secrets(local_text)
    } else {
        local_text.to_string()
    };

    if old == new {
        return String::new();
    }

    let diff = TextDiff::from_lines(&old, &new);
    let mut out = String::new();
    out.push_str(&format!("--- vault/{label}\n"));
    out.push_str(&format!("+++ local/{label}\n"));

    for group in diff.grouped_ops(3) {
        let first = group.first().unwrap();
        let last = group.last().unwrap();
        out.push_str(&format!(
            "@@ -{},{} +{},{} @@\n",
            first.old_range().start + 1,
            last.old_range().end - first.old_range().start,
            first.new_range().start + 1,
            last.new_range().end - first.new_range().start
        ));
        for op in group {
            for change in diff.iter_changes(&op) {
                let sign = match change.tag() {
                    ChangeTag::Delete => "-",
                    ChangeTag::Insert => "+",
                    ChangeTag::Equal => " ",
                };
                out.push_str(sign);
                out.push_str(change.value());
                if !change.value().ends_with('\n') {
                    out.push('\n');
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_secret_values_in_diff() {
        let old = "OPENAI_API_KEY=sk-old-123456\nAPP_ENV=dev\n";
        let new = "OPENAI_API_KEY=sk-new-999999\nAPP_ENV=prod\n";
        let diff = unified_diff(".env", old, new, true);
        assert!(!diff.contains("sk-old-123456"));
        assert!(!diff.contains("sk-new-999999"));
        assert!(diff.contains("-APP_ENV=dev"));
        assert!(diff.contains("+APP_ENV=prod"));
    }
}
