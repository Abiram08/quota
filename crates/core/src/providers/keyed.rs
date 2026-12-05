//! Providers that take one API key and answer one GET. Each row of [`ALL`]
//! is a provider: where its key comes from, its usage URL and a parser for
//! the response. Every URL below answered HTTP 401 to a made-up key (it
//! exists and wants a key), except where a note says otherwise.
//!
//! A prepaid balance has no fixed total, so it is shown as "$X left" with
//! a full bar, and as used up once it reaches zero. Nothing is invented.

use crate::json::{at, num, num_any, str_any, ts, ts_any};
use crate::{Limit, Provider, ProviderError, Unit};
use serde_json::Value;

type Parse = fn(&Value) -> Result<Vec<Limit>, ProviderError>;

pub struct Keyed {
    pub id: &'static str,
    pub name: &'static str,
    /// Environment variables holding the key, first set wins.
    pub env: &'static [&'static str],
    /// A file under the home folder that holds the key, and its JSON field.
    pub file: Option<(&'static str, &'static str)>,
    pub url: &'static str,
    /// Shown when the key is missing or rejected.
    pub hint: &'static str,
    parse: Parse,
}

pub static ALL: [Keyed; 6] = [
    // GLM Coding Plan. A bad key answers HTTP 200 with `code: 401` in the body.
    Keyed {
        id: "zai",
        name: "Z.AI",
        env: &["ZAI_API_KEY", "Z_AI_API_KEY"],
        file: None,
        url: "https://api.z.ai/api/monitor/usage/quota/limit",
        hint: "set ZAI_API_KEY",
        parse: zai,
    },
    // Kimi Code subscription (not the pay-as-you-go platform below).
    Keyed {
        id: "kimi-code",
        name: "Kimi Code",
        env: &["KIMI_CODE_API_KEY"],
        file: None,
        url: "https://api.kimi.com/coding/v1/usages",
        hint: "set KIMI_CODE_API_KEY",
        parse: kimi_code,
    },
    // Token Plan. The older `coding_plan/remains` wants a browser cookie;
    // this one takes the API key. Errors come as HTTP 200 with `base_resp`.
    Keyed {
        id: "minimax",
        name: "MiniMax",
        env: &["MINIMAX_API_KEY", "MINIMAX_CODING_API_KEY"],
        file: None,
        url: "https://api.minimax.io/v1/token_plan/remains",
        hint: "set MINIMAX_API_KEY",
        parse: minimax,
    },
    // `cmd login` writes `apiKey` to this file (field seen on a real install).
    Keyed {
        id: "commandcode",
        name: "Command Code",
        env: &["COMMAND_CODE_API_KEY"],
        file: Some((".commandcode/auth.json", "apiKey")),
        url: "https://api.commandcode.ai/alpha/billing/credits",
        hint: "run `cmd login`",
        parse: command_code,
    },
    // Documented: api-docs.deepseek.com/api/get-user-balance.
    Keyed {
        id: "deepseek",
        name: "DeepSeek",
        env: &["DEEPSEEK_API_KEY"],
        file: None,
        url: "https://api.deepseek.com/user/balance",
        hint: "set DEEPSEEK_API_KEY",
        parse: deepseek,
    },
    // Documented: platform.kimi.ai/docs/api/balance. USD on api.moonshot.ai.
    Keyed {
        id: "kimi",
        name: "Kimi API",
        env: &["MOONSHOT_API_KEY"],
        file: None,
        url: "https://api.moonshot.ai/v1/users/me/balance",
        hint: "set MOONSHOT_API_KEY",
        parse: kimi,
    },
];

pub fn find(id: &str) -> Option<&'static Keyed> {
    ALL.iter().find(|k| k.id == id)
}

impl Keyed {
    /// True when a key is set or its file exists. Reads nothing.
    pub fn present(&self) -> bool {
        self.env.iter().any(|e| std::env::var_os(e).is_some_and(|v| !v.is_empty()))
            || self.file.is_some_and(|(rel, _)| crate::paths::home().is_some_and(|h| h.join(rel).is_file()))
    }

    fn key(&self) -> Option<String> {
        let from_env = self.env.iter().find_map(|e| std::env::var(e).ok());
        let from_file = || {
            let (rel, field) = self.file?;
            let v = super::read_json(&crate::paths::home()?.join(rel), "").ok()?;
            str_any(&v, &[field]).map(str::to_string)
        };
        from_env.or_else(from_file).map(|k| k.trim().to_string()).filter(|k| !k.is_empty())
    }
}

impl Provider for &'static Keyed {
    fn id(&self) -> &'static str {
        self.id
    }

    fn name(&self) -> &'static str {
        self.name
    }

    fn fetch(&self) -> Result<Vec<Limit>, ProviderError> {
        let key = self.key().ok_or_else(|| ProviderError::NotConfigured(format!("no {} key; {}", self.name, self.hint)))?;
        let auth = format!("Bearer {key}");
        let body = crate::http::get_json(self.url, &[("Authorization", &auth)]).map_err(|e| match e {
            ProviderError::Auth(_) => ProviderError::Auth(format!("key rejected or expired; {}", self.hint)),
            other => other,
        })?;
        body_error(&body, self.hint)?;
        let mut limits = (self.parse)(&body)?;
        for l in &mut limits {
            l.provider = self.id.into();
        }
        Ok(limits)
    }
}

/// Errors some services send with HTTP 200: `success: false`, a non-zero
/// `base_resp.status_code` (MiniMax), or an auth `code` in the body.
fn body_error(v: &Value, hint: &str) -> Result<(), ProviderError> {
    let code = num_any(v, &["code"]).map(|c| c as i64);
    let minimax = at(v, &["base_resp", "status_code"]).and_then(num).map(|c| c as i64).filter(|c| *c != 0);
    let failed = v.get("success").and_then(Value::as_bool) == Some(false) || minimax.is_some();
    if matches!(code, Some(401 | 403)) || matches!(minimax, Some(1004)) {
        return Err(ProviderError::Auth(format!("key rejected or expired; {hint}")));
    }
    if failed {
        let msg = str_any(v, &["msg", "message"])
            .or_else(|| at(v, &["base_resp", "status_msg"]).and_then(Value::as_str))
            .unwrap_or("request refused");
        return Err(ProviderError::Unavailable(msg.chars().take(80).collect()));
    }
    Ok(())
}

fn limit(label: &str, used: f64, total: f64, unit: Unit, resets_at: Option<i64>, plan: Option<String>) -> Limit {
    Limit {
        provider: String::new(),
        account_label: plan,
        label: label.into(),
        used: used.max(0.0),
        limit: total.max(0.0),
        unit,
        window_start: None,
        resets_at,
    }
}

/// A prepaid balance: everything left while above zero, used up at zero.
fn balance(label: &str, amount: f64, unit: Unit, resets_at: Option<i64>) -> Limit {
    let left = amount.max(0.0);
    limit(label, if left > 0.0 { 0.0 } else { 1.0 }, left, unit, resets_at, None)
}

/// "5h", "7d" -> the labels the rest of the app uses.
fn window_label(secs: i64) -> String {
    match secs {
        18_000 => "Session (5h)".into(),
        604_800 => "Weekly".into(),
        s if s > 0 => format!("{} window", crate::format::duration(s)),
        _ => "Plan".into(),
    }
}

fn none_found(name: &str) -> ProviderError {
    ProviderError::Parse(format!("no usage in the {name} response"))
}

fn zai(v: &Value) -> Result<Vec<Limit>, ProviderError> {
    let data = at(v, &["data"]).unwrap_or(v);
    let rows = at(data, &["limits"]).and_then(Value::as_array).ok_or_else(|| none_found("Z.AI"))?;
    let plan = str_any(data, &["planName", "plan", "plan_type", "packageName", "level"]).and_then(super::plan_label);
    let out: Vec<Limit> = rows
        .iter()
        .filter_map(|row| {
            let used = num_any(row, &["percentage", "usagePercent", "percent"])?;
            let label = match (num_any(row, &["unit"]), num_any(row, &["number"])) {
                (Some(u), Some(n)) if u == 3.0 && n == 5.0 => "Session (5h)".to_string(),
                (Some(u), Some(n)) if u == 6.0 && n == 1.0 => "Weekly".to_string(),
                _ => match str_any(row, &["type"]) {
                    Some("TIME_LIMIT") => "Tool calls".to_string(),
                    Some("TOKENS_LIMIT") | None => "Session (5h)".to_string(),
                    Some(other) => crate::json::humanize(other),
                },
            };
            Some(limit(&label, used, 100.0, Unit::Percent, row.get("nextResetTime").and_then(ts), plan.clone()))
        })
        .collect();
    if out.is_empty() {
        return Err(none_found("Z.AI"));
    }
    Ok(out)
}

fn kimi_code(v: &Value) -> Result<Vec<Limit>, ProviderError> {
    let window = |w: &Value| {
        let n = num_any(w, &["duration"]).unwrap_or(0.0) as i64;
        let unit = match str_any(w, &["timeUnit"]).unwrap_or("") {
            "TIME_UNIT_MINUTE" => 60,
            "TIME_UNIT_HOUR" => 3_600,
            "TIME_UNIT_DAY" => 86_400,
            _ => 0,
        };
        n * unit
    };
    let row = |label: String, d: &Value| {
        let total = num_any(d, &["limit"])?;
        let used = num_any(d, &["used"]).or_else(|| num_any(d, &["remaining"]).map(|r| total - r))?;
        Some(limit(&label, used, total, Unit::Requests, ts_any(d, &["resetTime"]), None))
    };
    let mut out: Vec<Limit> = at(v, &["limits"])
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|l| row(window_label(at(l, &["window"]).map_or(0, window)), at(l, &["detail"])?))
        .collect();
    if let Some(u) = at(v, &["usage"]).and_then(|u| row("Weekly".into(), u)) {
        out.push(u);
    }
    if out.is_empty() {
        return Err(none_found("Kimi Code"));
    }
    Ok(out)
}

/// `current_*_usage_count` holds what is LEFT, not what was used (reported
/// in MiniMax-AI/MiniMax-M2 issue #99 and confirmed by several clients).
fn minimax(v: &Value) -> Result<Vec<Limit>, ProviderError> {
    let rows = at(v, &["model_remains"]).and_then(Value::as_array).ok_or_else(|| none_found("MiniMax"))?;
    let row = rows
        .iter()
        .find(|r| num_any(r, &["current_interval_total_count"]).is_some_and(|t| t > 0.0))
        .ok_or_else(|| ProviderError::Unavailable("no MiniMax Token Plan on this key".into()))?;
    let mut out = Vec::new();
    for (label, total, left, end) in [
        ("Session (5h)", "current_interval_total_count", "current_interval_usage_count", "end_time"),
        ("Weekly", "current_weekly_total_count", "current_weekly_usage_count", "weekly_end_time"),
    ] {
        if let (Some(t), Some(l)) = (num_any(row, &[total]), num_any(row, &[left])) {
            if t > 0.0 {
                out.push(limit(label, t - l, t, Unit::Requests, row.get(end).and_then(ts), None));
            }
        }
    }
    Ok(out)
}

fn command_code(v: &Value) -> Result<Vec<Limit>, ProviderError> {
    let c = at(v, &["credits"]).unwrap_or(v);
    let plan = str_any(c, &["planId"]).and_then(super::plan_label);
    let sum: f64 = ["monthlyCredits", "purchasedCredits", "freeCredits"].iter().filter_map(|k| num_any(c, &[k])).sum();
    if !["monthlyCredits", "purchasedCredits", "freeCredits"].iter().any(|k| c.get(*k).is_some()) {
        return Err(none_found("Command Code"));
    }
    let mut out = vec![Limit { account_label: plan.clone(), ..balance("Credits", sum, Unit::Usd, None) }];
    for (key, label) in [("fiveHour", "Session (5h)"), ("weekly", "Weekly")] {
        let Some(w) = at(c, &["windowLimits", key]) else { continue };
        if let (Some(used), Some(total)) = (num_any(w, &["used", "spent", "usage"]), num_any(w, &["limit", "max", "total"])) {
            out.push(limit(label, used, total, Unit::Usd, ts_any(w, &["resetsAt", "resetAt"]), plan.clone()));
        }
    }
    Ok(out)
}

/// Amounts arrive as strings ("110.00"); `num` reads both.
fn deepseek(v: &Value) -> Result<Vec<Limit>, ProviderError> {
    let infos = at(v, &["balance_infos"]).and_then(Value::as_array).ok_or_else(|| none_found("DeepSeek"))?;
    let pick = infos.iter().find(|i| str_any(i, &["currency"]) == Some("USD")).or_else(|| infos.first());
    let info = pick.ok_or_else(|| none_found("DeepSeek"))?;
    let unit = if str_any(info, &["currency"]) == Some("CNY") { Unit::Cny } else { Unit::Usd };
    let amount = num_any(info, &["total_balance"]).ok_or_else(|| none_found("DeepSeek"))?;
    Ok(vec![balance("Balance", amount, unit, None)])
}

fn kimi(v: &Value) -> Result<Vec<Limit>, ProviderError> {
    let amount = num_any(at(v, &["data"]).unwrap_or(v), &["available_balance"]).ok_or_else(|| none_found("Kimi"))?;
    Ok(vec![balance("Balance", amount, Unit::Usd, None)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn run(id: &str, v: Value) -> Vec<Limit> {
        (find(id).unwrap().parse)(&v).unwrap()
    }

    #[test]
    fn every_provider_has_a_unique_id_and_an_https_url() {
        for (i, k) in ALL.iter().enumerate() {
            assert!(k.url.starts_with("https://"), "{}", k.id);
            assert!(ALL[i + 1..].iter().all(|o| o.id != k.id), "{}", k.id);
            assert!(!k.env.is_empty(), "{}", k.id);
        }
    }

    #[test]
    fn balances_from_the_documented_examples() {
        // DeepSeek docs: strings, one currency.
        let l = run("deepseek", json!({"is_available": true, "balance_infos": [
            {"currency": "CNY", "total_balance": "110.00", "granted_balance": "10.00", "topped_up_balance": "100.00"}]}));
        assert_eq!((l[0].limit, l[0].unit, l[0].percent_left()), (110.0, Unit::Cny, 100.0));
        // Kimi docs.
        let l = run("kimi", json!({"code": 0, "data": {"available_balance": 49.58894, "voucher_balance": 46.58893, "cash_balance": 3.00001}, "scode": "0x0", "status": true}));
        assert!((l[0].limit - 49.58894).abs() < 1e-9);
    }

    #[test]
    fn an_empty_balance_is_used_up() {
        let l = run("deepseek", json!({"balance_infos": [{"currency": "USD", "total_balance": "0.00"}]}));
        assert_eq!(l[0].percent_left(), 0.0);
    }

    #[test]
    fn windows_from_plan_responses() {
        let l = run("zai", json!({"code": 200, "success": true, "data": {"planName": "pro", "limits": [
            {"type": "TOKENS_LIMIT", "unit": 3, "number": 5, "percentage": 40, "nextResetTime": 1_800_000_000_000_i64},
            {"type": "TIME_LIMIT", "percentage": 2}]}}));
        assert_eq!((l[0].label.as_str(), l[0].used, l[0].resets_at), ("Session (5h)", 40.0, Some(1_800_000_000)));
        assert_eq!((l[1].label.as_str(), l[0].account_label.as_deref()), ("Tool calls", Some("Pro")));

        let l = run("kimi-code", json!({"usage": {"limit": 100, "used": 30, "remaining": 70, "resetTime": "2026-12-08T00:00:00Z"},
            "limits": [{"window": {"duration": 300, "timeUnit": "TIME_UNIT_MINUTE"}, "detail": {"limit": 50, "remaining": 45}}]}));
        assert_eq!((l[0].label.as_str(), l[0].used), ("Session (5h)", 5.0));
        assert_eq!((l[1].label.as_str(), l[1].used, l[1].limit), ("Weekly", 30.0, 100.0));

        // MiniMax: the "usage" count is what is left.
        let l = run("minimax", json!({"model_remains": [
            {"model_name": "video", "current_interval_total_count": 0},
            {"model_name": "MiniMax-M", "current_interval_total_count": 1500, "current_interval_usage_count": 1437, "end_time": 1_800_000_000_000_i64}],
            "base_resp": {"status_code": 0}}));
        assert_eq!((l[0].used, l[0].limit, l[0].resets_at), (63.0, 1500.0, Some(1_800_000_000)));

        let l = run("commandcode", json!({"credits": {"planId": "go", "monthlyCredits": 0.084, "purchasedCredits": 0, "freeCredits": 0,
            "windowLimits": {"fiveHour": {"used": 0, "limit": 14}, "weekly": {"used": 0, "limit": 35}}}}));
        assert_eq!((l[0].label.as_str(), l[0].limit, l[0].account_label.as_deref()), ("Credits", 0.084, Some("Go")));
        assert_eq!((l[1].limit, l[2].limit), (14.0, 35.0));
    }

    #[test]
    fn errors_inside_a_200_are_caught() {
        // Bodies seen from the live endpoints with a made-up key.
        let minimax = json!({"base_resp": {"status_code": 1004, "status_msg": "login fail"}});
        let zai = json!({"code": 401, "msg": "token expired or incorrect", "success": false});
        assert!(matches!(body_error(&minimax, "x"), Err(ProviderError::Auth(_))));
        assert!(matches!(body_error(&zai, "x"), Err(ProviderError::Auth(_))));
        assert!(body_error(&json!({"code": 20000, "status": true}), "x").is_ok());
        assert!(matches!(run_err("zai", json!({"data": {}})), ProviderError::Parse(_)));
    }

    fn run_err(id: &str, v: Value) -> ProviderError {
        (find(id).unwrap().parse)(&v).unwrap_err()
    }
}
