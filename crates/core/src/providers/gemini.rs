//! Gemini CLI (Google Cloud Code Assist quota).
//!
//! Verified on Windows:
//! * Sign-in: `%USERPROFILE%\.gemini\oauth_creds.json` with
//!   `access_token`, `refresh_token`, `expiry_date` (unix ms). Written by
//!   Gemini CLI. Quota never writes this file.
//! * Optional project: `GOOGLE_CLOUD_PROJECT` / `GOOGLE_CLOUD_PROJECT_ID`,
//!   else `POST …/v1internal:loadCodeAssist` returns `cloudaicompanionProject`.
//! * Usage: `POST …/v1internal:retrieveUserQuota` with the existing access
//!   token.
//!
//! The token is never refreshed here (that is Gemini CLI's job): an expired
//! sign-in asks the user to run `gemini`.

use super::read_json;
use crate::json::{at, num_any, str_any, ts};
use crate::{Limit, Provider, ProviderError, Unit};
use serde_json::Value;
use std::path::PathBuf;

const LOAD_URL: &str = "https://cloudcode-pa.googleapis.com/v1internal:loadCodeAssist";
const QUOTA_URL: &str = "https://cloudcode-pa.googleapis.com/v1internal:retrieveUserQuota";
const SKEW_SECS: i64 = 60;

pub struct Gemini;

fn config_dir() -> Option<PathBuf> {
    crate::paths::home().map(|h| h.join(".gemini"))
}

impl Provider for Gemini {
    fn id(&self) -> &'static str {
        "gemini"
    }

    fn name(&self) -> &'static str {
        "Gemini CLI"
    }

    fn fetch(&self) -> Result<Vec<Limit>, ProviderError> {
        let now = crate::time::now();
        let dir = config_dir().ok_or_else(|| ProviderError::NotConfigured("USERPROFILE is not set".into()))?;
        let creds = read_json(&dir.join("oauth_creds.json"), "not signed in to Gemini CLI")?;
        let token = access_token(&creds, now)?;
        let auth = format!("Bearer {token}");
        let headers = [("Authorization", auth.as_str())];
        let project = env_project().or_else(|| discover_project(&headers)).ok_or_else(|| {
            ProviderError::Unavailable("no Google Cloud project; run Gemini CLI once or set GOOGLE_CLOUD_PROJECT".into())
        })?;
        let body = crate::http::post_json(QUOTA_URL, &headers, &format!(r#"{{"project":{}}}"#, json_str(&project)))
            .map_err(|e| match e {
                ProviderError::Auth(_) => ProviderError::Auth("signed out or token expired; run `gemini`".into()),
                other => other,
            })?;
        parse_quota(&body)
    }
}

fn env_project() -> Option<String> {
    ["GOOGLE_CLOUD_PROJECT", "GOOGLE_CLOUD_PROJECT_ID", "GCP_PROJECT", "GCLOUD_PROJECT"]
        .iter()
        .find_map(|k| std::env::var(k).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// The saved access token, only while it is still valid. Never refreshed.
fn access_token(creds: &Value, now: i64) -> Result<String, ProviderError> {
    let access = str_any(creds, &["access_token"])
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| ProviderError::NotConfigured("not signed in to Gemini CLI".into()))?;
    let expired = num_any(creds, &["expiry_date"]).is_some_and(|ms| (ms / 1000.0) as i64 <= now + SKEW_SECS);
    if expired {
        return Err(ProviderError::Auth("token expired; run `gemini` to renew it".into()));
    }
    Ok(access.to_string())
}

fn discover_project(headers: &[(&str, &str)]) -> Option<String> {
    let body = r#"{"metadata":{"ideType":"IDE_UNSPECIFIED","platform":"PLATFORM_UNSPECIFIED","pluginType":"GEMINI"}}"#;
    let v = crate::http::post_json(LOAD_URL, headers, body).ok()?;
    str_any(&v, &["cloudaicompanionProject"]).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

pub fn parse_quota(v: &Value) -> Result<Vec<Limit>, ProviderError> {
    let buckets = at(v, &["buckets"]).and_then(Value::as_array).ok_or_else(|| {
        ProviderError::Parse("no quota buckets in Gemini response".into())
    })?;
    let mut out = Vec::new();
    for b in buckets {
        let remaining = num_any(b, &["remainingFraction"]).filter(|f| f.is_finite());
        let Some(remaining) = remaining else { continue };
        let remaining = remaining.clamp(0.0, 1.0);
        let used = ((1.0 - remaining) * 100.0).clamp(0.0, 100.0);
        let model = str_any(b, &["modelId"]).filter(|s| !s.is_empty());
        let kind = str_any(b, &["tokenType"]).filter(|s| !s.is_empty());
        let label = match (model, kind) {
            (Some(m), Some(k)) => format!("{m} ({k})"),
            (Some(m), None) => m.to_string(),
            (None, Some(k)) => crate::json::humanize(k),
            (None, None) => "Quota".into(),
        };
        out.push(Limit {
            provider: "gemini".into(),
            account_label: None,
            label,
            used,
            limit: 100.0,
            unit: Unit::Percent,
            window_start: None,
            resets_at: b.get("resetTime").and_then(ts),
        });
    }
    if out.is_empty() {
        return Err(ProviderError::Parse("Gemini quota buckets had no remainingFraction".into()));
    }
    Ok(out)
}

fn json_str(s: &str) -> String {
    serde_json::Value::String(s.to_string()).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::parse_rfc3339;

    #[test]
    fn remaining_fraction_to_percent() {
        let v = serde_json::json!({"buckets":[
            {"remainingFraction": 0.72, "resetTime": "2026-12-03T12:00:00Z", "modelId": "gemini-2.5-pro", "tokenType": "INPUT"},
            {"remainingFraction": 1, "modelId": "gemini-2.5-flash"}
        ]});
        let l = parse_quota(&v).unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].label, "gemini-2.5-pro (INPUT)");
        assert!((l[0].used - 28.0).abs() < 0.01);
        assert_eq!(l[0].resets_at, parse_rfc3339("2026-12-03T12:00:00Z"));
        assert_eq!((l[1].label.as_str(), l[1].used), ("gemini-2.5-flash", 0.0));
    }

    #[test]
    fn garbage() {
        assert!(parse_quota(&serde_json::json!({})).is_err());
        assert!(parse_quota(&serde_json::json!({"buckets":[{"x":1}]})).is_err());
    }

    #[test]
    fn an_expired_sign_in_is_not_refreshed() {
        let creds = serde_json::json!({"access_token": "a", "refresh_token": "r", "expiry_date": 1_000_000});
        assert_eq!(access_token(&creds, 0).unwrap(), "a");
        assert_eq!(access_token(&creds, 2_000).unwrap_err().kind(), "auth");
        assert!(access_token(&serde_json::json!({"refresh_token": "r"}), 0).is_err());
    }
}
