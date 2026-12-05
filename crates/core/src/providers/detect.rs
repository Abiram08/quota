//! Whether a provider's sign-in exists on this PC, before the user agrees to
//! connect it. Only checks that files exist (or that a known env key is set);
//! for OpenRouter, whether OpenCode's file names an OpenRouter login.

use std::path::PathBuf;

fn env_set(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|v| !v.is_empty())
}

fn exists(path: Option<PathBuf>) -> bool {
    path.is_some_and(|p| p.exists())
}

pub fn sign_in_found(provider: &str) -> bool {
    let home = |rel: &str| exists(crate::paths::home().map(|h| h.join(rel)));
    match provider {
        "claude" => home(".claude/.credentials.json"),
        "codex" => home(".codex/auth.json"),
        "grok" => home(".grok/auth.json"),
        "copilot" => {
            home(".copilot")
                || exists(crate::paths::local().map(|l| l.join("github-copilot")))
                || ["Code", "Code - Insiders", "Cursor", "Windsurf"].iter().any(|editor| {
                    let rel = format!("{editor}/User/globalStorage/github.copilot-chat");
                    exists(crate::paths::roaming().map(|r| r.join(rel)))
                })
        }
        "gemini" => home(".gemini/oauth_creds.json"),
        "opencode" => env_set("OPENCODE_API_KEY") || super::opencode_dir().is_some_and(|d| d.join("auth.json").is_file()),
        "openrouter" => {
            env_set("OPENROUTER_API_KEY") || super::opencode_dir().is_some_and(|d| d.join("auth.json").is_file())
        }
        id => super::keyed::find(id).is_some_and(|k| k.present()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_provider_has_no_sign_in() {
        assert!(!sign_in_found("nope"));
    }
}
