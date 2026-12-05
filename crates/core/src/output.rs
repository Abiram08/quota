//! Words the tray builds from a snapshot: the tooltip's most urgent limits
//! and provider messages shown as sentences.

use crate::snapshot::Snapshot;
use crate::{pace, Limit};

/// `no active plan` -> `No active plan` (provider messages are lowercase
/// fragments; shown alone they read as sentences).
pub fn sentence_case(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Short provider name used in compact text (tooltip).
pub fn short_name(id: &str, name: &str) -> String {
    match id {
        "claude" => "Claude".into(),
        "copilot" => "Copilot".into(),
        _ => name.to_string(),
    }
}

/// The most urgent limits as `(provider_display_name, limit)`.
pub fn most_urgent(snap: &Snapshot, now: i64, n: usize) -> Vec<(String, &Limit)> {
    let mut v: Vec<(String, &Limit)> = snap
        .providers
        .iter()
        .flat_map(|p| p.limits.iter().map(move |l| (short_name(&p.id, &p.name), l)))
        .filter(|(_, l)| !l.has_reset(now))
        .collect();
    v.sort_by(|a, b| pace::urgency(a.1, now).total_cmp(&pace::urgency(b.1, now)));
    v.truncate(n);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentences_and_short_names() {
        assert_eq!(sentence_case("no active plan"), "No active plan");
        assert_eq!(sentence_case(""), "");
        assert_eq!(short_name("claude", "Claude Code"), "Claude");
        assert_eq!(short_name("grok", "Grok"), "Grok");
    }
}
