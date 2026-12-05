//! Grok CLI (xAI) plan usage.
//!
//! Verified on Windows with Grok CLI 1.0.92 (the same source T3 Code reads):
//! * Sign-in: `%USERPROFILE%\.grok\auth.json` (`GROK_HOME` overrides the
//!   folder), keyed `"https://auth.x.ai::b1a00492-073a-47ea-816f-4c329264a828"`
//!   (older logins: `"https://accounts.x.ai/sign-in"`), with `key`,
//!   `auth_mode`, `expires_at`. `auth_mode: "api_key"` has no plan usage.
//! * Usage: `GET https://cli-chat-proxy.grok.com/v1/billing?format=credits`
//!   with `Authorization: Bearer <key>` returned HTTP 200:
//!   `config.{creditUsagePercent, currentPeriod.{type, start, end}}`, type
//!   `USAGE_PERIOD_TYPE_WEEKLY` or `_MONTHLY`. HTTP 403 means the xAI account
//!   is not in Privacy Mode.
//! * Plan: that response carries no plan name. Grok CLI caches it in
//!   `settings_cache.json`: `payload` is a JSON string holding
//!   `settings.subscription_tier_display` (e.g. `"SuperGrok"`).
//!
//! The token is never refreshed here; Grok refreshes it when it runs.

use super::{plan_label, read_json};
use crate::json::{at, num_any, str_any, ts_any};
use crate::{Limit, Provider, ProviderError, Unit};
use serde_json::Value;

const USAGE_URL: &str = "https://cli-chat-proxy.grok.com/v1/billing?format=credits";
const AUTH_KEYS: [&str; 2] = ["https://auth.x.ai::b1a00492-073a-47ea-816f-4c329264a828", "https://accounts.x.ai/sign-in"];

pub struct Grok;

impl Provider for Grok {
    fn id(&self) -> &'static str {
        "grok"
    }

    fn name(&self) -> &'static str {
        "Grok"
    }

    fn fetch(&self) -> Result<Vec<Limit>, ProviderError> {
        let now = crate::time::now();
        let home = std::env::var_os("GROK_HOME")
            .filter(|v| !v.is_empty())
            .map(std::path::PathBuf::from)
            .or_else(|| crate::paths::home().map(|h| h.join(".grok")))
            .ok_or_else(|| ProviderError::NotConfigured("USERPROFILE is not set".into()))?;
        let auth = read_json(&home.join("auth.json"), "not signed in")?;
        let cred = AUTH_KEYS
            .iter()
            .find_map(|k| auth.get(*k))
            .ok_or_else(|| ProviderError::NotConfigured("not signed in; run `grok login`".into()))?;
        if str_any(cred, &["auth_mode"]) == Some("api_key") {
            return Err(ProviderError::NotConfigured("Grok uses an API key; no plan limits".into()));
        }
        let token = str_any(cred, &["key"])
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .ok_or_else(|| ProviderError::NotConfigured("no Grok sign-in token".into()))?;
        if ts_any(cred, &["expires_at"]).is_some_and(|exp| exp <= now) {
            return Err(ProviderError::Auth("token expired; run `grok` to refresh it".into()));
        }

        let bearer = format!("Bearer {token}");
        let body = crate::http::get_json(USAGE_URL, &[("Authorization", bearer.as_str())]).map_err(|e| {
            if e.message().contains("403") {
                ProviderError::Auth("turn on Privacy Mode in your xAI account to share usage".into())
            } else {
                e
            }
        })?;
        let mut limits = parse_usage(&body)?;
        if let Some(plan) = read_json(&home.join("settings_cache.json"), "").ok().as_ref().and_then(cached_plan) {
            for l in &mut limits {
                l.account_label.get_or_insert_with(|| plan.clone());
            }
        }
        Ok(limits)
    }
}

pub fn parse_usage(v: &Value) -> Result<Vec<Limit>, ProviderError> {
    let cfg = at(v, &["config"]).ok_or_else(|| ProviderError::Parse("no config in Grok usage response".into()))?;
    let period = at(cfg, &["currentPeriod"]);
    let kind = period.and_then(|p| str_any(p, &["type"])).map(|t| t.trim_start_matches("USAGE_PERIOD_TYPE_"));
    let label = match kind {
        Some("WEEKLY") => "Weekly",
        Some("MONTHLY") => "Monthly",
        _ => "Plan",
    };
    let window_start = period.and_then(|p| ts_any(p, &["start"]));
    let resets_at = period.and_then(|p| ts_any(p, &["end"]));
    // No percent yet in a known period means nothing used.
    let used = num_any(cfg, &["creditUsagePercent"])
        .or_else(|| (label != "Plan" && window_start < resets_at).then_some(0.0))
        .filter(|u| u.is_finite())
        .ok_or_else(|| ProviderError::Parse("no usage percent in Grok response".into()))?;
    Ok(vec![Limit {
        provider: "grok".into(),
        account_label: tier_label(v),
        label: label.into(),
        used: used.clamp(0.0, 1000.0),
        limit: 100.0,
        unit: Unit::Percent,
        window_start,
        resets_at,
    }])
}

/// The plan name in Grok CLI's `settings_cache.json`.
fn cached_plan(v: &Value) -> Option<String> {
    let payload: Value = serde_json::from_str(str_any(v, &["payload"])?).ok()?;
    let name = str_any(at(&payload, &["settings"])?, &["subscription_tier_display"])?.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// SuperGrok / X Premium+ / Free from `subscriptionTier` (or snake_case).
fn tier_label(v: &Value) -> Option<String> {
    let raw = str_any(v, &["subscriptionTier", "subscription_tier"])
        .or_else(|| at(v, &["config"]).and_then(|c| str_any(c, &["subscriptionTier", "subscription_tier"])))
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    let key = raw.to_ascii_lowercase().replace('-', "_");
    Some(match key.as_str() {
        "supergrok" => "SuperGrok".into(),
        "supergrok_heavy" => "SuperGrok Heavy".into(),
        "supergrok_lite" => "SuperGrok Lite".into(),
        "x_premium_plus" | "premium_plus" => "X Premium+".into(),
        "x_premium" | "premium" => "X Premium".into(),
        "x_basic" | "basic" => "X Basic".into(),
        "free" => "Free".into(),
        "api_key" => "API key".into(),
        _ => plan_label(raw)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_weekly_credits() {
        // Shape observed from the live endpoint (other fields trimmed).
        let v = serde_json::json!({
            "subscriptionTier": "SuperGrok",
            "config": {
            "currentPeriod": {"type": "USAGE_PERIOD_TYPE_WEEKLY",
                "start": "2026-11-29T21:49:37.559+05:30", "end": "2026-12-06T21:49:37.559+05:30"},
            "creditUsagePercent": 28.0,
            "productUsage": [{"product": "GrokBot", "usagePercent": 5.0}]
        }});
        let l = parse_usage(&v).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!((l[0].label.as_str(), l[0].used, l[0].limit), ("Weekly", 28.0, 100.0));
        assert_eq!(l[0].account_label.as_deref(), Some("SuperGrok"));
        assert_eq!(l[0].resets_at.unwrap() - l[0].window_start.unwrap(), 7 * 86_400);
    }

    #[test]
    fn missing_percent_in_known_period_is_zero_and_garbage_errors() {
        let v = serde_json::json!({"config": {"currentPeriod": {"type": "USAGE_PERIOD_TYPE_MONTHLY",
            "start": "2026-11-01T00:00:00Z", "end": "2026-12-01T00:00:00Z"}}});
        assert_eq!(parse_usage(&v).unwrap()[0].used, 0.0);
        assert!(parse_usage(&serde_json::json!({})).is_err());
        assert!(parse_usage(&serde_json::json!({"config": {}})).is_err());
    }

    #[test]
    fn plan_from_the_settings_cache() {
        let v = serde_json::json!({"payload": r#"{"settings":{"subscription_tier":null,"subscription_tier_display":"SuperGrok"}}"#});
        assert_eq!(cached_plan(&v).as_deref(), Some("SuperGrok"));
        assert_eq!(cached_plan(&serde_json::json!({"payload": "not json"})), None);
        assert_eq!(cached_plan(&serde_json::json!({})), None);
    }

    #[test]
    fn machine_tier_ids() {
        let v = serde_json::json!({"subscription_tier": "supergrok_heavy", "config": {
            "currentPeriod": {"type": "USAGE_PERIOD_TYPE_WEEKLY",
                "start": "2026-11-01T00:00:00Z", "end": "2026-11-08T00:00:00Z"},
            "creditUsagePercent": 1.0
        }});
        assert_eq!(parse_usage(&v).unwrap()[0].account_label.as_deref(), Some("SuperGrok Heavy"));
    }
}
