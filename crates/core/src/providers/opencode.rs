//! OpenCode Go usage (rolling / weekly / monthly).
//!
//! Verified against the documented Go usage API:
//! * Key, first found wins: `OPENCODE_API_KEY`; then OpenCode's `auth.json`
//!   -> `opencode-go.key` (`%USERPROFILE%\.local\share\opencode`).
//! * `GET https://opencode.ai/inference/go/v1/usage` with
//!   `Authorization: Bearer <key>` returns
//!   `usage.{rolling,weekly,monthly}.{status,percent,resetsAt}`.
//! * HTTP 403 with no Go subscription is reported as unavailable, not as a
//!   rejected key.

use crate::json::{at, num_any, str_any, ts};
use crate::{Limit, Provider, ProviderError, Unit};
use serde_json::Value;

const USAGE_URL: &str = "https://opencode.ai/inference/go/v1/usage";

pub struct OpenCode;

fn env_key() -> Option<String> {
    std::env::var("OPENCODE_API_KEY").ok().map(|k| k.trim().to_string()).filter(|k| !k.is_empty())
}

fn opencode_go_key() -> Option<String> {
    super::opencode_auth()
        .as_ref()
        .and_then(|v| at(v, &["opencode-go"]))
        .and_then(|e| str_any(e, &["key"]))
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(str::to_string)
}

fn find_key() -> Result<String, ProviderError> {
    env_key().or_else(opencode_go_key).ok_or_else(|| {
        ProviderError::NotConfigured(
            "no OpenCode Go key (set OPENCODE_API_KEY, or sign in to OpenCode Go)".into(),
        )
    })
}

impl Provider for OpenCode {
    fn id(&self) -> &'static str {
        "opencode"
    }

    fn name(&self) -> &'static str {
        "OpenCode"
    }

    fn fetch(&self) -> Result<Vec<Limit>, ProviderError> {
        let key = find_key()?;
        let auth = format!("Bearer {key}");
        let body = crate::http::get_json(USAGE_URL, &[("Authorization", &auth)]).map_err(|e| {
            if e.message().contains("403") {
                ProviderError::Unavailable("OpenCode Go subscription required".into())
            } else if matches!(e, ProviderError::Auth(_)) {
                ProviderError::Auth("OpenCode key rejected; sign in again in OpenCode".into())
            } else {
                e
            }
        })?;
        parse_usage(&body)
    }
}

pub fn parse_usage(v: &Value) -> Result<Vec<Limit>, ProviderError> {
    let usage = at(v, &["usage"]).ok_or_else(|| ProviderError::Parse("no usage in OpenCode response".into()))?;
    let mut out = Vec::new();
    for (key, label) in [("rolling", "Session (5h)"), ("weekly", "Weekly"), ("monthly", "Monthly")] {
        let Some(w) = at(usage, &[key]) else { continue };
        let percent = num_any(w, &["percent"]).filter(|p| p.is_finite()).unwrap_or(0.0);
        let used = if str_any(w, &["status"]) == Some("rate-limited") {
            percent.max(100.0)
        } else {
            percent
        };
        out.push(Limit {
            provider: "opencode".into(),
            account_label: Some("Go".into()),
            label: label.into(),
            used: used.clamp(0.0, 1000.0),
            limit: 100.0,
            unit: Unit::Percent,
            window_start: None,
            resets_at: w.get("resetsAt").and_then(ts),
        });
    }
    if out.is_empty() {
        return Err(ProviderError::Parse("OpenCode usage had no windows".into()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::parse_rfc3339;

    #[test]
    fn documented_go_windows() {
        let v = serde_json::json!({"usage": {
            "rolling": {"status": "ok", "percent": 30, "resetsAt": "2026-11-21T15:00:00.000Z"},
            "weekly": {"status": "rate-limited", "percent": 99, "resetsAt": "2026-11-23T00:00:00.000Z"},
            "monthly": {"status": "ok", "percent": 50, "resetsAt": "2026-12-01T00:00:00.000Z"}
        }});
        let l = parse_usage(&v).unwrap();
        assert_eq!(l.len(), 3);
        assert_eq!((l[0].label.as_str(), l[0].used), ("Session (5h)", 30.0));
        assert_eq!(l[1].used, 100.0, "rate-limited weekly is spent");
        assert_eq!(l[2].resets_at, parse_rfc3339("2026-12-01T00:00:00Z"));
        assert_eq!(l[0].account_label.as_deref(), Some("Go"));
    }

    #[test]
    fn garbage() {
        assert!(parse_usage(&serde_json::json!({})).is_err());
        assert!(parse_usage(&serde_json::json!({"usage": {}})).is_err());
    }
}
