//! Snapshot -> plain rows for the popup. Pure and unit-tested; the Slint
//! files only display what this produces.
//!
//! The home is one row per connected provider: its tightest limit as a bar
//! of what is used and the time until it resets. A row opens in place to
//! show every limit. Pace stays in the CLI, the tray tooltip and
//! notifications.

use quota_core::config::{ResetTimers, UsageMode};
use quota_core::snapshot::Snapshot;
use quota_core::tokens::{Report, Source};
use quota_core::{format, output, Limit, Unit};

/// Mirrors `Logo` in ui/components/logo.slint. `None` = show the initial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Logo {
    None,
    Claude,
    OpenAi,
    Cursor,
    Copilot,
    OpenRouter,
}

pub fn logo_for(provider: &str) -> Logo {
    match provider {
        "claude" => Logo::Claude,
        "codex" | "chatgpt" | "openai" => Logo::OpenAi,
        "cursor" => Logo::Cursor,
        "copilot" => Logo::Copilot,
        "openrouter" => Logo::OpenRouter,
        _ => Logo::None,
    }
}

fn initial(name: &str) -> String {
    name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_ascii_uppercase().to_string()).unwrap_or_default()
}

/// Short names on the home cards and the Add account page.
/// Codex is the tool; the menu calls that account ChatGPT.
pub fn popup_name(id: &str) -> &'static str {
    match id {
        "claude" => "Claude",
        "codex" => "ChatGPT",
        "cursor" => "Cursor",
        "copilot" => "Copilot",
        "openrouter" => "OpenRouter",
        _ => "Provider",
    }
}

/// `Next update in 5m` / `Updating…`.
pub fn footer(now: i64, refreshing: bool, next_update_at: Option<i64>) -> String {
    if refreshing {
        return "Updating…".into();
    }
    match next_update_at {
        Some(t) if t > now => format!("Next update in {}", format::duration(t - now)),
        Some(_) => "Updating soon".into(),
        None => "Paused".into(),
    }
}

/// First run: every provider has been checked and none is connected, so
/// the popup opens on the welcome page instead of an empty home page.
pub fn is_welcome(snap: &Snapshot) -> bool {
    !snap.providers.is_empty() && snap.providers.iter().all(|p| p.is_unavailable())
}


fn amount_text(v: f64, unit: Unit) -> String {
    match unit {
        Unit::Percent => format!("{}%", v.max(0.0).floor() as i64),
        Unit::Requests => format!("{} req", v.max(0.0).round() as i64),
        _ => format::amount(v.max(0.0), unit),
    }
}

fn token_source(id: &str) -> Option<Source> {
    match id {
        "claude" => Some(Source::Claude),
        "codex" => Some(Source::Codex),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Home list and provider cards

/// What the home pages need besides the snapshot. `low_left` and `hot_left`
/// are the notification thresholds (30 and 10 unless the user changed them):
/// at or under `low_left` a limit is running out, and at or under `hot_left`
/// its bar is red.
#[derive(Clone, Copy)]
pub struct HomeQuery<'a> {
    pub now: i64,
    pub stale_after: i64,
    pub mode: UsageMode,
    pub timers: ResetTimers,
    pub low_left: f64,
    pub hot_left: f64,
    pub report: Option<&'a Report>,
}

/// `(orange threshold, red threshold)` from the user's notice list.
/// The list is stored highest first. An empty list uses 30 and 10.
pub fn level_bands(thresholds: &[f64]) -> (f64, f64) {
    let low = thresholds.first().copied().unwrap_or(30.0);
    let hot = thresholds.last().copied().unwrap_or(10.0).min(low);
    (low, hot)
}

fn tone_of(left: f64, low: f64, hot: f64) -> i32 {
    if left <= hot {
        2
    } else if left <= low {
        1
    } else {
        0
    }
}

fn used_up(l: &Limit) -> bool {
    (l.limit > 0.0 && l.used >= l.limit) || l.percent_left() <= 0.0
}

/// The figure beside a bar, in words, as Settings asks: `58% left` or
/// `42% used`, `$15.00 left`, `50 req left`. The bar itself always shows
/// what is used, so the word says which number this is.
fn figure(l: &Limit, mode: UsageMode) -> String {
    let left = l.percent_left();
    match (mode, l.unit) {
        (UsageMode::Left, Unit::Percent) => format!("{}% left", left.floor() as i64),
        (UsageMode::Used, Unit::Percent) => format!("{}% used", (100.0 - left).floor() as i64),
        (UsageMode::Left, u) => format!("{} left", amount_text((l.limit - l.used).max(0.0), u)),
        (UsageMode::Used, u) => format!("{} used", amount_text(l.used.max(0.0), u)),
    }
}

/// `Resets in 3h 38m` / `Resets Wed 21:44`; empty when there is no date.
fn reset_phrase(l: &Limit, now: i64, timers: ResetTimers) -> String {
    match l.resets_at {
        Some(t) if timers == ResetTimers::Absolute => format!("Resets {}", format::clock(t, now)),
        Some(t) => format!("Resets in {}", format::duration((t - now).max(0))),
        None => String::new(),
    }
}

fn copy_of(name: &str, label: &str, l: &Limit, now: i64, timers: ResetTimers) -> String {
    let when = reset_phrase(l, now, timers);
    let when = if when.is_empty() { "No reset date".to_string() } else { when };
    format!("{name} {label}: {when}")
}

/// One line on a provider's card.
#[derive(Debug, Clone, PartialEq)]
pub struct UsageLine {
    pub header: String,
    pub label: String,
    /// 0 = bar, 1 = text (no bar).
    pub kind: i32,
    pub fill: f64,
    pub amount: String,
    pub reset: String,
    pub tone: i32,
    pub copy: String,
    pub a11y: String,
}

/// One provider's card, opened from its row on the home list.
#[derive(Debug, Clone, PartialEq)]
pub struct UsageCard {
    pub id: String,
    pub logo: Logo,
    pub initial: String,
    pub name: String,
    pub stale: bool,
    pub error: String,
    pub hint: String,
    pub connected: bool,
    pub lines: Vec<UsageLine>,
}

fn usage_line(name: &str, l: &Limit, header: String, q: &HomeQuery) -> UsageLine {
    let copy = copy_of(name, &l.label, l, q.now, q.timers);
    if l.has_reset(q.now) {
        return UsageLine {
            header,
            label: l.label.clone(),
            kind: 1,
            fill: 0.0,
            amount: "—".into(),
            reset: "Window ended · refresh to update".into(),
            tone: 0,
            copy,
            a11y: format!("{}: the window ended, refresh to update", l.label),
        };
    }
    let left = l.percent_left();
    let fill = (100.0 - left) / 100.0;
    let amount = figure(l, q.mode);
    let tone = tone_of(left, q.low_left, q.hot_left);
    let reset = reset_phrase(l, q.now, q.timers);
    let mut a11y = format!("{}: {amount}", l.label);
    if !reset.is_empty() {
        a11y.push_str(&format!(", {reset}"));
    }
    if used_up(l) {
        a11y.push_str(", used up");
    } else if tone == 2 {
        a11y.push_str(", almost gone");
    } else if tone == 1 {
        a11y.push_str(", running low");
    }
    UsageLine { header, label: l.label.clone(), kind: 0, fill: fill.clamp(0.0, 1.0), amount, reset, tone, copy, a11y }
}

fn today_line(id: &str, report: Option<&Report>, now: i64) -> Option<UsageLine> {
    let src = token_source(id)?;
    let r = report?;
    if r.get(src).files == 0 {
        return None;
    }
    let today = quota_core::tokens::local_day(now);
    let total = r.sum(src, today, today);
    // A scan that found nothing today is not a row. "0 tokens" is noise.
    if total == 0 {
        return None;
    }
    let amount = format!("{} tokens", format::count(total as f64));
    Some(UsageLine {
        header: String::new(),
        label: "Today".into(),
        kind: 1,
        fill: 0.0,
        amount: amount.clone(),
        reset: String::new(),
        tone: 0,
        copy: String::new(),
        a11y: format!("Today, {amount}"),
    })
}

/// One card per enabled provider, in settings order. Accounts with different
/// labels become separate groups inside the card. Quota does not invent a
/// second account: a tool that reports one plan is one group.
pub fn usage_cards(snap: &Snapshot, enabled: &[String], q: &HomeQuery) -> Vec<UsageCard> {
    let hints = connectors(snap, None);
    enabled
        .iter()
        .map(|id| {
            let name = popup_name(id).to_string();
            let hint = hints.iter().find(|c| c.id == id).map(|c| c.how.clone()).unwrap_or_default();
            let mut card = UsageCard {
                id: id.clone(),
                logo: logo_for(id),
                initial: initial(&name),
                name: name.clone(),
                stale: false,
                error: String::new(),
                hint: String::new(),
                connected: false,
                lines: vec![],
            };
            match snap.provider(id) {
                None => {
                    card.error = "Not checked yet".into();
                    card.hint = "Quota checks it on the next update.".into();
                }
                Some(p) if p.is_unavailable() => {
                    card.error = output::sentence_case(p.error.as_ref().map(|e| e.message.as_str()).unwrap_or("unavailable"));
                    card.hint = hint;
                }
                Some(p) => {
                    card.connected = true;
                    card.stale = p.stale || p.fetched_at.is_some_and(|t| q.now - t > q.stale_after);
                    if p.stale {
                        if let Some(e) = &p.error {
                            card.error = output::sentence_case(&e.message);
                        }
                    }
                    let mut last: Option<String> = None;
                    for l in &p.limits {
                        let title = l.account_label.clone().unwrap_or_default();
                        let header = if last.as_deref() != Some(title.as_str()) {
                            last = Some(title.clone());
                            title
                        } else {
                            String::new()
                        };
                        card.lines.push(usage_line(&name, l, header, q));
                    }
                    if let Some(today) = today_line(id, q.report, q.now) {
                        card.lines.push(today);
                    }
                }
            }
            card
        })
        .collect()
}

/// True when no enabled provider has limits, so the home is the welcome.
pub fn show_empty(cards: &[UsageCard]) -> bool {
    !cards.iter().any(|c| c.connected)
}

/// One provider on the home list.
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderRow {
    pub logo: Logo,
    pub initial: String,
    pub name: String,
    /// 0..=1 of the tightest limit that is used.
    pub fill: f64,
    /// Time until that limit resets: `12h 51m`. Empty when it has no date.
    pub time: String,
    /// 0 plenty left (green), 1 running low (orange), 2 almost gone (red).
    pub tone: i32,
    /// A word beside the name only when there is news, else empty.
    pub status: String,
    /// 0 neutral, 1 orange, 2 red.
    pub status_tone: i32,
    pub a11y: String,
}

/// One row per connected provider, in settings order, with the same order
/// and count as the connected cards, so row `i` opens card `i`. The row
/// shows the provider's tightest current limit (least left): how much of it
/// is used, and how long until it resets. A limit whose window has ended is
/// skipped; with none left the row has an empty bar and no time.
pub fn provider_rows(snap: &Snapshot, enabled: &[String], q: &HomeQuery) -> Vec<ProviderRow> {
    enabled
        .iter()
        .filter_map(|id| {
            let p = snap.provider(id).filter(|p| !p.is_unavailable())?;
            let name = popup_name(id);
            let tightest = p.limits.iter().filter(|l| !l.has_reset(q.now)).min_by(|a, b| a.percent_left().total_cmp(&b.percent_left()));
            let (fill, time, tone, mut a11y) = match tightest {
                Some(l) => {
                    let left = l.percent_left();
                    let used = (100.0 - left).clamp(0.0, 100.0);
                    let time = l.resets_at.map(|t| format::duration((t - q.now).max(0))).unwrap_or_default();
                    let mut a11y = format!("{name}, {}: {}% used", l.label, used.floor() as i64);
                    if !time.is_empty() {
                        a11y.push_str(&format!(", resets in {time}"));
                    }
                    (used / 100.0, time, tone_of(left, q.low_left, q.hot_left), a11y)
                }
                None => (0.0, String::new(), 0, format!("{name}: no current limit, refresh to update")),
            };
            // News only: most rows say nothing here.
            let (status, status_tone) = if tightest.is_some_and(used_up) {
                ("Used up", 2)
            } else if tone == 2 {
                ("Almost gone", 2)
            } else if tone == 1 {
                ("Running low", 1)
            } else if p.stale {
                ("Older data", 0)
            } else {
                ("", 0)
            };
            if !status.is_empty() {
                a11y = format!("{a11y}. {status}");
            }
            Some(ProviderRow {
                logo: logo_for(id),
                initial: initial(name),
                name: name.to_string(),
                fill,
                time,
                tone,
                status: status.into(),
                status_tone,
                a11y,
            })
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Add account

#[derive(Debug, Clone, PartialEq)]
pub struct Connector {
    pub id: &'static str,
    pub logo: Logo,
    pub initial: String,
    pub name: String,
    /// Short name for the Add account page (`ChatGPT`, `Claude`).
    pub label: String,
    pub state: String,
    pub how: String,
    pub connected: bool,
    /// Words for the sign-in link, e.g. "Sign in at claude.ai/login".
    pub link_label: String,
    /// Official sign-in page. Empty when this provider has none.
    pub link_url: String,
}

/// Official account pages. Each one is the provider's own site. Opening it
/// does not sign Quota in; Quota still only reads the sign-in that tool saves.
const ACCOUNT_LINKS: &[(&str, &str, &str)] = &[
    ("claude", "Sign in at claude.ai/login", "https://claude.ai/login"),
    ("codex", "Sign in at chatgpt.com", "https://chatgpt.com/"),
    ("cursor", "Sign in at cursor.com", "https://cursor.com/"),
    ("copilot", "Sign in at github.com/login", "https://github.com/login"),
    ("openrouter", "Open openrouter.ai/keys", "https://openrouter.ai/keys"),
];

fn account_link(id: &str) -> (String, String) {
    ACCOUNT_LINKS
        .iter()
        .find(|(provider, _, _)| *provider == id)
        .map(|(_, label, url)| ((*label).to_string(), (*url).to_string()))
        .unwrap_or_default()
}

/// True only for the sign-in pages this app knows. Anything else stays closed.
pub fn is_account_link(url: &str) -> bool {
    ACCOUNT_LINKS.iter().any(|(_, _, known)| *known == url)
}

/// What to do next on Add account, or on a card when Quota cannot meter the tool.
fn connector_how(id: &str, name: &str, p: Option<&quota_core::snapshot::ProviderSnapshot>, default: &str) -> String {
    let Some(p) = p else {
        return default.to_string();
    };
    if !p.is_unavailable() {
        return if id == "openrouter" {
            "Using your OpenRouter API key on this PC.".into()
        } else {
            format!("Using your {name} sign-in on this PC.")
        };
    }
    let Some(e) = p.error.as_ref() else {
        return default.to_string();
    };
    match e.kind.as_str() {
        "not_configured" => default.to_string(),
        "auth" => format!("Sign-in expired. Sign in again in {name}, then choose Check again."),
        // "Refresh" is the footer button's exact label.
        "network" => "Check your connection, then choose Refresh.".into(),
        "unavailable" if e.message.to_lowercase().contains("encrypt") => {
            "Cursor encrypts its sign-in, so Quota can't read it.".into()
        }
        "unavailable" if e.message.to_lowercase().contains("plan") => {
            "This GitHub account has no Copilot plan.".into()
        }
        _ => output::sentence_case(&e.message),
    }
}

/// Every provider Quota can meter, with its state from the last refresh
/// and how to connect it. Quota has no login of its own: connecting means
/// signing in to the tool, whose saved sign-in Quota then reads.
/// `enabled`: the providers turned on in Settings (None = all of them).
pub fn connectors(snap: &Snapshot, enabled: Option<&[String]>) -> Vec<Connector> {
    const LIST: [(&str, &str, &str); 5] = [
        ("claude", "Claude Code", "Run `claude` in a terminal and sign in."),
        ("codex", "Codex", "Run `codex login` in a terminal."),
        ("cursor", "Cursor", "Sign in inside Cursor."),
        ("copilot", "GitHub Copilot", "Sign in to GitHub Copilot in your editor."),
        ("openrouter", "OpenRouter", "Set OPENROUTER_API_KEY, or sign in to OpenRouter in OpenCode."),
    ];
    LIST.iter()
        .map(|(id, name, how)| {
            let (link_label, link_url) = account_link(id);
            if enabled.is_some_and(|e| !e.iter().any(|x| x == id)) {
                return Connector {
                    id,
                    logo: logo_for(id),
                    initial: initial(name),
                    name: (*name).to_string(),
                    label: popup_name(id).to_string(),
                    state: "Turned off".into(),
                    how: "Turn it on in Settings.".into(),
                    connected: false,
                    link_label,
                    link_url,
                };
            }
            let p = snap.provider(id);
            let connected = p.is_some_and(|p| !p.is_unavailable());
            let state = match p {
                None => "Not checked yet".to_string(),
                Some(p) if !p.is_unavailable() => "Connected".to_string(),
                Some(p) => match p.error.as_ref().map(|e| e.kind.as_str()) {
                    Some("not_configured") => "Not signed in".into(),
                    Some("auth") => "Sign-in expired".into(),
                    Some("network") => "Can't reach it".into(),
                    _ => "Not available".into(),
                },
            };
            let how = connector_how(id, name, p, how);
            Connector {
                id,
                logo: logo_for(id),
                initial: initial(name),
                name: (*name).to_string(),
                label: popup_name(id).to_string(),
                state,
                how,
                connected,
                link_label,
                link_url,
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Settings

/// Poll interval choices in Settings, in seconds.
pub const POLL_CHOICES: [u64; 4] = [180, 300, 600, 900];

/// (index into `POLL_CHOICES` or -1, note shown when it is not a choice).
pub fn poll_choice(secs: u64) -> (i32, String) {
    match POLL_CHOICES.iter().position(|c| *c == secs) {
        Some(i) => (i as i32, String::new()),
        None => (-1, format!("config.toml sets every {}.", format::duration(secs as i64))),
    }
}

/// System, Light, Dark -> 0, 1, 2.
pub fn theme_index(t: quota_core::config::Theme) -> i32 {
    use quota_core::config::Theme;
    match t {
        Theme::System => 0,
        Theme::Light => 1,
        Theme::Dark => 2,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProviderToggle {
    pub id: &'static str,
    pub logo: Logo,
    pub initial: String,
    pub name: String,
    pub state: String,
    pub enabled: bool,
}

/// One row per supported provider for the Settings page.
pub fn provider_toggles(snap: &Snapshot, enabled: &[String]) -> Vec<ProviderToggle> {
    connectors(snap, Some(enabled))
        .into_iter()
        .map(|c| {
            let on = enabled.iter().any(|e| e == c.id);
            let state = if on { c.state } else { "Off".to_string() };
            ProviderToggle { id: c.id, logo: c.logo, initial: c.initial, name: c.name, state, enabled: on }
        })
        .collect()
}

/// The enabled list after flipping `id`, in the canonical provider order.
pub fn toggled(enabled: &[String], id: &str) -> Vec<String> {
    let on = enabled.iter().any(|e| e == id);
    quota_core::providers::ALL_IDS
        .iter()
        .filter(|p| if **p == id { !on } else { enabled.iter().any(|e| e == *p) })
        .map(|p| p.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use quota_core::ProviderError;

    const H: i64 = 3600;
    const LEFT: UsageMode = UsageMode::Left;
    const REL: ResetTimers = ResetTimers::Relative;

    fn limit(provider: &str, label: &str, used: f64, start: Option<i64>, end: Option<i64>) -> Limit {
        Limit {
            provider: provider.into(),
            account_label: Some("Pro".into()),
            label: label.into(),
            used,
            limit: 100.0,
            unit: Unit::Percent,
            window_start: start,
            resets_at: end,
        }
    }

    fn sample() -> Snapshot {
        let mut s = Snapshot::default();
        s.apply(
            "claude",
            "Claude Code",
            Ok(vec![
                // 50% after 1h of 5h: behind, runs out at 2h.
                limit("claude", "Session", 50.0, Some(0), Some(5 * H)),
                // 20% after 50h of 100h: ahead.
                limit("claude", "Weekly", 20.0, Some(-49 * H), Some(51 * H)),
            ]),
            H,
        );
        s.apply("codex", "Codex", Ok(vec![limit("codex", "Monthly", 18.0, Some(-17 * H), Some(83 * H))]), H);
        s.apply("cursor", "Cursor", Err(ProviderError::Unavailable("token is encrypted".into())), H);
        s
    }

    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn footer_and_welcome() {
        assert_eq!(footer(0, false, Some(300)), "Next update in 5m");
        assert_eq!(footer(0, true, Some(300)), "Updating…");
        assert_eq!(footer(0, false, None), "Paused");
        assert!(!is_welcome(&sample()));
        assert!(!is_welcome(&Snapshot::default()), "not before the first check");
        let mut none = Snapshot::default();
        none.apply("cursor", "Cursor", Err(ProviderError::Unavailable("x".into())), H);
        assert!(is_welcome(&none));
        assert_eq!(logo_for("grok"), Logo::None);
        assert_eq!(initial("Grok"), "G");
    }

    #[test]
    fn connector_states() {
        let c = connectors(&sample(), None);
        assert_eq!(c.len(), 5);
        assert_eq!((c[0].name.as_str(), c[0].state.as_str(), c[0].connected), ("Claude Code", "Connected", true));
        assert!(c[0].how.starts_with("Using your Claude Code sign-in"));
        assert_eq!(c[0].link_url, "https://claude.ai/login");
        assert_eq!(c[0].link_label, "Sign in at claude.ai/login");
        assert!(is_account_link(&c[0].link_url));
        assert!(!is_account_link("https://example.com"));
        assert_eq!((c[2].name.as_str(), c[2].state.as_str()), ("Cursor", "Not available"));
        assert_eq!(c[2].link_url, "https://cursor.com/");
        assert_eq!(c[3].state, "Not checked yet", "Copilot is not in the sample snapshot");
        assert!(c[2].how.contains("encrypt"), "Cursor encryption gets a plain next step: {}", c[2].how);
    }

    #[test]
    fn settings_rows() {
        let on = ids(&["claude", "cursor"]);
        let t = provider_toggles(&sample(), &on);
        assert_eq!(t.len(), 5);
        assert_eq!((t[0].name.as_str(), t[0].state.as_str(), t[0].enabled), ("Claude Code", "Connected", true));
        assert_eq!((t[1].state.as_str(), t[1].enabled), ("Off", false));
        assert_eq!(t[2].state, "Not available", "Cursor is on but unusable");
        assert_eq!(toggled(&on, "codex"), vec!["claude", "codex", "cursor"], "canonical order");
        assert_eq!(toggled(&on, "claude"), vec!["cursor"]);
        assert_eq!(poll_choice(300), (1, String::new()));
        assert_eq!(poll_choice(240).0, -1);
        assert!(poll_choice(240).1.contains("4m"));
    }

    fn query<'a>() -> HomeQuery<'a> {
        HomeQuery { now: H, stale_after: 360, mode: LEFT, timers: REL, low_left: 30.0, hot_left: 10.0, report: None }
    }

    #[test]
    fn home_pages_follow_the_menu() {
        let enabled = ids(&["codex", "claude", "cursor"]);
        let cards = usage_cards(&sample(), &enabled, &query());
        assert_eq!(cards.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["ChatGPT", "Claude", "Cursor"]);
        assert!(cards[0].connected && cards[0].lines[0].header == "Pro");
        assert_eq!(cards[0].lines[0].amount, "82% left");
        assert!((cards[0].lines[0].fill - 0.18).abs() < 1e-6, "a bar shows what is used");
        assert_eq!(cards[0].lines[0].tone, 0);
        assert_eq!((cards[1].lines[0].label.as_str(), cards[1].lines[0].amount.as_str(), cards[1].lines[1].header.as_str()), ("Session", "50% left", ""));
        assert_eq!(cards[1].lines[1].amount, "80% left");
        assert!(!cards[2].connected && cards[2].error == "Token is encrypted");
        assert!(!show_empty(&cards));
        assert!(show_empty(&usage_cards(&Snapshot::default(), &enabled, &query())));
        assert_eq!(level_bands(&[30.0, 10.0]), (30.0, 10.0));
        assert_eq!(level_bands(&[]), (30.0, 10.0));
        // Used mode changes the words; the bar shows what is used either way.
        let mut used = query();
        used.mode = UsageMode::Used;
        let weekly = &usage_cards(&sample(), &ids(&["claude"]), &used)[0].lines[1];
        assert_eq!(weekly.amount, "20% used");
        assert!((weekly.fill - 0.2).abs() < 1e-6);
        let usd = Limit { unit: Unit::Usd, limit: 20.0, used: 5.0, ..limit("openrouter", "Credits", 0.0, None, Some(10 * H)) };
        let mut snap = Snapshot::default();
        snap.apply("openrouter", "OpenRouter", Ok(vec![usd]), H);
        assert_eq!(usage_cards(&snap, &ids(&["openrouter"]), &query())[0].lines[0].amount, "$15.00 left");
    }

    #[test]
    fn home_rows_show_the_tightest_limit_used() {
        let enabled = ids(&["codex", "claude", "cursor"]);
        let rows = provider_rows(&sample(), &enabled, &query());
        // Cursor is not connected: no row. Same order and count as the connected cards.
        assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["ChatGPT", "Claude"]);
        let cards = usage_cards(&sample(), &enabled, &query());
        assert_eq!(cards.iter().filter(|c| c.connected).count(), rows.len());
        // Claude: Session is 50% used (tighter than Weekly at 20%), resets at 5h, now is 1h.
        assert!((rows[1].fill - 0.5).abs() < 1e-6);
        assert_eq!((rows[1].time.as_str(), rows[1].tone), ("4h 0m", 0));
        assert!(rows[1].a11y.contains("Session: 50% used, resets in 4h 0m"), "{}", rows[1].a11y);
        assert_eq!(rows[1].status, "", "nothing to report: no status word");
        // 89% used: orange. 95% used: red.
        let mut snap = Snapshot::default();
        snap.apply("codex", "Codex", Ok(vec![limit("codex", "Monthly", 89.0, Some(0), Some(100 * H))]), H);
        snap.apply("claude", "Claude Code", Ok(vec![limit("claude", "Weekly", 95.0, Some(0), None)]), H);
        let rows = provider_rows(&snap, &ids(&["codex", "claude"]), &query());
        assert_eq!((rows[0].tone, rows[1].tone), (1, 2));
        assert_eq!((rows[0].status.as_str(), rows[0].status_tone), ("Running low", 1));
        assert_eq!((rows[1].status.as_str(), rows[1].status_tone), ("Almost gone", 2));
        let mut gone = Snapshot::default();
        gone.apply("codex", "Codex", Ok(vec![limit("codex", "Monthly", 100.0, Some(0), Some(100 * H))]), H);
        assert_eq!(provider_rows(&gone, &ids(&["codex"]), &query())[0].status, "Used up");
        assert_eq!(rows[1].time, "", "no reset date: no time");
        // Every window ended: an empty bar and no time.
        let mut ended = Snapshot::default();
        ended.apply("codex", "Codex", Ok(vec![limit("codex", "Monthly", 40.0, Some(-10 * H), Some(0))]), H);
        let row = &provider_rows(&ended, &ids(&["codex"]), &query())[0];
        assert_eq!((row.fill, row.time.as_str()), (0.0, ""));
    }

    #[test]
    fn card_groups_and_today() {
        let mut session = limit("claude", "Session", 100.0, Some(0), Some(5 * H));
        session.account_label = Some("Personal".into());
        let mut weekly = limit("claude", "Weekly", 25.0, Some(0), Some(100 * H));
        weekly.account_label = Some("Work".into());
        let mut monthly = limit("codex", "Monthly", 89.0, Some(0), Some(100 * H));
        monthly.account_label = Some("Plus".into());
        let mut snap = Snapshot::default();
        snap.apply("claude", "Claude Code", Ok(vec![session, weekly]), H);
        snap.apply("codex", "Codex", Ok(vec![monthly]), H);
        // Two account labels are two groups, and a real token total is a Today line.
        let now = quota_core::time::parse_rfc3339("2026-11-12T12:00:00Z").unwrap();
        let today = quota_core::tokens::local_day(now);
        let mut report = Report::default();
        report.claude.files = 1;
        report.claude.days.insert(today, 2_400_000);
        let q = HomeQuery { now, report: Some(&report), ..query() };
        let lines = &usage_cards(&snap, &ids(&["claude"]), &q)[0].lines;
        assert_eq!((lines[0].header.as_str(), lines[1].header.as_str(), lines[2].label.as_str()), ("Personal", "Work", "Today"));
        assert_eq!((lines[2].kind, lines[2].amount.as_str()), (1, "2.4M tokens"));
        // Files exist, but nothing was counted today: no Today row.
        report.codex.files = 1;
        let q0 = HomeQuery { now, report: Some(&report), ..query() };
        let codex = &usage_cards(&snap, &ids(&["codex"]), &q0)[0].lines;
        assert!(codex.iter().all(|l| l.label != "Today"));
        // 7% left is red, not orange.
        assert_eq!(tone_of(7.0, 30.0, 10.0), 2);
        assert_eq!(tone_of(18.0, 30.0, 10.0), 1);
    }
}
