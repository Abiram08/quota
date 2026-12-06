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
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Logo {
    None,
    Claude,
    OpenAi,
    Copilot,
    OpenRouter,
    Grok,
    Gemini,
    OpenCode,
    Zai,
    Kimi,
    MiniMax,
    CommandCode,
    DeepSeek,
}

pub fn logo_for(provider: &str) -> Logo {
    match provider {
        "claude" => Logo::Claude,
        "codex" | "chatgpt" | "openai" => Logo::OpenAi,
        "copilot" => Logo::Copilot,
        "openrouter" => Logo::OpenRouter,
        "grok" => Logo::Grok,
        "gemini" => Logo::Gemini,
        "opencode" => Logo::OpenCode,
        "zai" => Logo::Zai,
        "kimi" | "kimi-code" => Logo::Kimi,
        "minimax" => Logo::MiniMax,
        "commandcode" => Logo::CommandCode,
        "deepseek" => Logo::DeepSeek,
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
        "grok" => "Grok",
        "copilot" => "Copilot",
        "openrouter" => "OpenRouter",
        "gemini" => "Gemini",
        "opencode" => "OpenCode",
        "zai" => "Z.AI",
        "kimi-code" => "Kimi Code",
        "minimax" => "MiniMax",
        "commandcode" => "Command Code",
        "deepseek" => "DeepSeek",
        "kimi" => "Kimi API",
        _ => "Provider",
    }
}

/// How fresh the numbers are, and when they update next:
/// `Updated 2m ago · next in 3m`, `Updating…`, `Not checked yet · next in 5m`.
pub fn footer(now: i64, refreshing: bool, next_update_at: Option<i64>, fetched_at: i64) -> String {
    if refreshing {
        return "Updating…".into();
    }
    let age = now - fetched_at;
    let fresh = if fetched_at <= 0 {
        "Not checked yet".to_string()
    } else if age < 60 {
        "Updated just now".to_string()
    } else {
        format!("Updated {} ago", format::duration(age))
    };
    match next_update_at {
        Some(t) if t > now => format!("{fresh} · next in {}", format::duration(t - now)),
        Some(_) => format!("{fresh} · updating soon"),
        None => format!("{fresh} · paused"),
    }
}

/// Nothing is connected yet, including a brand-new install whose first
/// check has not finished. The popup opens on Connect an account.
pub fn is_welcome(snap: &Snapshot) -> bool {
    snap.providers.iter().all(|p| p.is_unavailable())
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
    /// Providers the user pinned to the top.
    pub pinned: &'a [String],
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

/// How much of a bar is filled, 0..=1. The bar shows the same number as the
/// words beside it: what is left by default (a short red bar is almost
/// gone, as in the CLI), or what is used when Settings asks for that.
fn bar_fill(left_percent: f64, mode: UsageMode) -> f64 {
    let left = left_percent.clamp(0.0, 100.0);
    match mode {
        UsageMode::Left => left / 100.0,
        UsageMode::Used => (100.0 - left) / 100.0,
    }
}

/// The figure beside a bar, in words, as Settings asks: `58% left` or
/// `42% used`, `$15.00 left`, `50 req left`. The bar shows the same number
/// (see `bar_fill`).
fn figure(l: &Limit, mode: UsageMode) -> String {
    let (n, word) = headline(l, mode);
    format!("{n} {word}")
}

/// A home row's headline: the number and its word, as Settings asks.
/// `("9%", "left")`, `("42%", "used")`, `("$15.00", "left")`.
fn headline(l: &Limit, mode: UsageMode) -> (String, String) {
    let left = l.percent_left();
    match (mode, l.unit) {
        (UsageMode::Left, Unit::Percent) => (format!("{}%", left.floor() as i64), "left".into()),
        (UsageMode::Used, Unit::Percent) => (format!("{}%", (100.0 - left).floor() as i64), "used".into()),
        (UsageMode::Left, u) => (amount_text((l.limit - l.used).max(0.0), u), "left".into()),
        (UsageMode::Used, u) => (amount_text(l.used.max(0.0), u), "used".into()),
    }
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_lowercase().chain(c).collect(),
        None => String::new(),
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
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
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
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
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
    let fill = bar_fill(left, q.mode);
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
    let hints = connectors(snap, None, &Probe::NONE);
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
                    card.error = NOT_CHECKED.into();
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

const NOT_CHECKED: &str = "Not checked yet";

/// The heading over the providers that show no limits: `Checking` while
/// every one of them is waiting for its first check, else `Needs attention`.
pub fn offline_title(offline: &[UsageCard]) -> &'static str {
    if offline.iter().all(|c| c.error == NOT_CHECKED) {
        "Checking"
    } else {
        "Needs attention"
    }
}

/// True when no enabled provider has limits, so the home is the welcome.
pub fn show_empty(cards: &[UsageCard]) -> bool {
    !cards.iter().any(|c| c.connected)
}

/// One provider on the home list.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ProviderRow {
    pub logo: Logo,
    pub initial: String,
    pub name: String,
    /// 0..=1 of the bar, the same number as `figure` (left, or used per Settings).
    pub fill: f64,
    /// The row's headline number for its tightest limit: `9%`, `$15.00`, `—`.
    pub figure: String,
    /// The word under the figure: `left` or `used`; empty with no figure.
    pub figure_note: String,
    /// Which limit, and when it resets: `Monthly · resets in 1d 5h`.
    pub detail: String,
    /// 0 plenty left (green), 1 running low (orange), 2 almost gone (red).
    pub tone: i32,
    /// `Older data` when the last check failed, else empty. How much is left
    /// is said by the figure and the section heading.
    pub status: String,
    /// 0 neutral, 1 orange, 2 red.
    pub status_tone: i32,
    pub a11y: String,
    pub id: String,
    /// The plan this account is on (`Pro`, `Free`), when the provider reports it.
    pub plan: String,
    /// 0 Pinned, 1 Running out, 2 On track, 3 Used up.
    pub group: i32,
    pub pinned: bool,
    pub beta: bool,
}

/// Which home section a connected provider belongs to.
fn group_of(id: &str, p: &quota_core::snapshot::ProviderSnapshot, q: &HomeQuery) -> i32 {
    if q.pinned.iter().any(|x| x == id) {
        return 0;
    }
    let tightest = p.limits.iter().filter(|l| !l.has_reset(q.now)).min_by(|a, b| a.percent_left().total_cmp(&b.percent_left()));
    match tightest {
        Some(l) if used_up(l) => 3,
        Some(l) if tone_of(l.percent_left(), q.low_left, q.hot_left) >= 1 => 1,
        _ => 2,
    }
}

/// Connected providers sorted into the home sections (Pinned, Running out,
/// On track, Used up), keeping settings order inside each. Rows and cards
/// both take this order, so row `i` still opens card `i`. Providers that
/// are not connected keep their place after them.
pub fn home_order(snap: &Snapshot, enabled: &[String], q: &HomeQuery) -> Vec<String> {
    let mut on: Vec<(i32, &String)> = Vec::new();
    let mut off: Vec<&String> = Vec::new();
    for id in enabled {
        match snap.provider(id).filter(|p| !p.is_unavailable()) {
            Some(p) => on.push((group_of(id, p, q), id)),
            None => off.push(id),
        }
    }
    on.sort_by_key(|(g, _)| *g);
    on.into_iter().map(|(_, id)| id.clone()).chain(off.into_iter().cloned()).collect()
}

/// One row per connected provider, in settings order, with the same order
/// and count as the connected cards, so row `i` opens card `i`. The row
/// shows the provider's tightest current limit (least left) as a bar that
/// follows Settings (what is left by default), and how long until it resets. A limit whose window has ended is
/// skipped; with none left the row has an empty bar and no time.
pub fn provider_rows(snap: &Snapshot, enabled: &[String], q: &HomeQuery) -> Vec<ProviderRow> {
    enabled
        .iter()
        .filter_map(|id| {
            let p = snap.provider(id).filter(|p| !p.is_unavailable())?;
            let name = popup_name(id);
            let tightest = p.limits.iter().filter(|l| !l.has_reset(q.now)).min_by(|a, b| a.percent_left().total_cmp(&b.percent_left()));
            let (fill, figure, figure_note, detail, tone) = match tightest {
                Some(l) => {
                    let left = l.percent_left();
                    let (figure, note) = headline(l, q.mode);
                    let reset = reset_phrase(l, q.now, q.timers);
                    let detail = if used_up(l) {
                        match l.resets_at {
                            Some(t) => format!("{} · back in {}", l.label, format::duration((t - q.now).max(0))),
                            None => format!("{} · used up", l.label),
                        }
                    } else if reset.is_empty() {
                        l.label.clone()
                    } else {
                        format!("{} · {}", l.label, lower_first(&reset))
                    };
                    (bar_fill(left, q.mode), figure, note, detail, tone_of(left, q.low_left, q.hot_left))
                }
                None => (0.0, "—".into(), String::new(), "Window ended · updating".into(), 0),
            };
            // The words, so colour is never the only cue.
            let (word, status_tone) = if tightest.is_some_and(used_up) {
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
            let group = group_of(id, p, q);
            // The figure already says how much is left, in words, and the
            // section headings say Running out and Used up. Older data is the
            // one thing nothing else on the row says.
            let status = if status_tone == 0 { word } else { "" };
            let mut a11y = format!("{name}, {detail}, {figure} {figure_note}").trim_end().to_string();
            if !word.is_empty() {
                a11y = format!("{a11y}. {word}");
            }
            let plan = p.limits.iter().find_map(|l| l.account_label.clone()).unwrap_or_default();
            Some(ProviderRow {
                id: id.clone(),
                plan,
                group,
                pinned: q.pinned.iter().any(|x| x == id),
                beta: quota_core::providers::is_beta(id),
                logo: logo_for(id),
                initial: initial(name),
                name: name.to_string(),
                fill,
                figure,
                figure_note,
                detail,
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

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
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
    /// Words for the web link, e.g. "Open claude.ai". Short: it shares a row with Disconnect.
    pub link_label: String,
    /// Official sign-in page. Empty when this provider has none.
    pub link_url: String,
    /// The user chose Connect: Quota may read this sign-in.
    pub enabled: bool,
    /// A sign-in was found on this PC (file exists; not read).
    pub found: bool,
    /// "Sign in with Claude Code": runs the tool's own login in a terminal.
    /// Empty when the tool has no login command or it is not installed.
    pub sign_in_label: String,
    pub beta: bool,
}

/// Each tool's own login command, run in a terminal when the user asks.
/// The tool signs in (or renews an expired sign-in) itself; Quota never
/// writes a token. Copilot and OpenRouter have no such command.
const SIGN_IN: &[(&str, &str, &str, &[&str])] = &[
    ("claude", "Sign in with Claude Code", "claude", &[]),
    ("codex", "Sign in with Codex", "codex", &["login"]),
    ("grok", "Sign in with Grok CLI", "grok", &["login"]),
    ("gemini", "Sign in with Gemini CLI", "gemini", &[]),
    ("opencode", "Sign in with OpenCode", "opencode", &["auth", "login"]),
    ("commandcode", "Sign in with Command Code", "cmd", &["login"]),
];

/// `(program, args)` for a provider's login command.
pub fn sign_in_command(id: &str) -> Option<(&'static str, &'static [&'static str])> {
    SIGN_IN.iter().find(|s| s.0 == id).map(|s| (s.2, s.3))
}

/// What Quota may check on this PC without reading a sign-in:
/// whether one exists, and whether a program is installed.
pub struct Probe<'a> {
    pub found: &'a dyn Fn(&str) -> bool,
    pub installed: &'a dyn Fn(&str) -> bool,
}

fn never(_: &str) -> bool {
    false
}

impl Probe<'static> {
    /// For callers that only need states and hints, not the Connect page.
    pub const NONE: Probe<'static> = Probe { found: &never, installed: &never };
}

/// Official account pages. Each one is the provider's own site. Opening it
/// does not sign Quota in; Quota still only reads the sign-in that tool saves.
const ACCOUNT_LINKS: &[(&str, &str, &str)] = &[
    ("claude", "Open claude.ai", "https://claude.ai/login"),
    ("codex", "Open chatgpt.com", "https://chatgpt.com/"),
    ("copilot", "Open github.com", "https://github.com/login"),
    ("grok", "Open grok.com", "https://grok.com/"),
    ("openrouter", "Get a key at openrouter.ai/keys", "https://openrouter.ai/keys"),
    ("zai", "Get a key at z.ai", "https://z.ai/manage-apikey/apikey-list"),
    ("kimi-code", "Open kimi.com", "https://www.kimi.com/code"),
    ("minimax", "Get a key at minimax.io", "https://platform.minimax.io/user-center/basic-information/interface-key"),
    ("deepseek", "Get a key at deepseek.com", "https://platform.deepseek.com/api_keys"),
    ("kimi", "Get a key at platform.kimi.ai", "https://platform.kimi.ai/console/api-keys"),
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
        return if matches!(id, "openrouter" | "zai" | "deepseek" | "kimi" | "minimax" | "kimi-code") {
            format!("Using your {name} API key on this PC.")
        } else {
            format!("Using your {name} sign-in on this PC.")
        };
    }
    let Some(e) = p.error.as_ref() else {
        return default.to_string();
    };
    match e.kind.as_str() {
        "not_configured" => default.to_string(),
        "auth" if sign_in_command(id).is_some() => {
            format!("Your {name} sign-in expired. Sign in with {name} to renew it, then choose Check again.")
        }
        "auth" => format!("Sign-in expired. Sign in again in {name}, then choose Check again."),
        // "Refresh" is the footer button's exact label.
        "network" => "Check your connection, then choose Refresh.".into(),
        "unavailable" if id == "copilot" && e.message.to_lowercase().contains("plan") => {
            "This GitHub account has no Copilot plan.".into()
        }
        _ => output::sentence_case(&e.message),
    }
}

/// Every provider Quota can meter, with its state from the last refresh
/// and how to connect it. Quota has no login of its own: connecting means
/// signing in to the tool, whose saved sign-in Quota then reads.
/// `enabled`: the providers the user chose to connect (None = all of them).
/// A provider not connected is never read: only `probe` looks at it.
pub fn connectors(snap: &Snapshot, enabled: Option<&[String]>, probe: &Probe) -> Vec<Connector> {
    let fixed = [
        ("claude", "Claude Code", "Run `claude` in a terminal and sign in."),
        ("codex", "Codex", "Run `codex login` in a terminal."),
        ("copilot", "GitHub Copilot", "Sign in to GitHub Copilot in your editor."),
        ("grok", "Grok", "Run `grok login` in a terminal."),
        ("openrouter", "OpenRouter", "Set OPENROUTER_API_KEY, or sign in to OpenRouter in OpenCode."),
        ("gemini", "Gemini CLI", "Run `gemini` in a terminal and sign in."),
        ("opencode", "OpenCode Go", "Run `opencode auth login`, or set OPENCODE_API_KEY."),
    ];
    let keyed = quota_core::providers::keyed::ALL.iter().map(|k| {
        let how = match k.file {
            Some(_) => format!("Sign in with Command Code, or set {}.", k.env[0]),
            None => format!("Set {} to your {} API key, then restart Quota.", k.env[0], k.name),
        };
        (k.id, k.name, how)
    });
    let list: Vec<(&str, &str, String)> =
        fixed.into_iter().map(|(id, name, how)| (id, name, how.to_string())).chain(keyed).collect();
    list.iter()
        .map(|(id, name, how)| {
            let how = how.as_str();
            let (link_label, link_url) = account_link(id);
            let found = (probe.found)(id);
            let sign_in = sign_in_command(id)
                .filter(|(program, _)| (probe.installed)(program))
                .and_then(|_| SIGN_IN.iter().find(|s| s.0 == *id))
                .map(|s| s.1.to_string())
                .unwrap_or_default();
            if enabled.is_some_and(|e| !e.iter().any(|x| x == id)) {
                let (state, how) = if found {
                    let what = if matches!(*id, "openrouter" | "zai" | "deepseek" | "kimi" | "minimax" | "kimi-code") { "API key" } else { "sign-in" };
                    (
                        "Ready to connect".to_string(),
                        format!("Found your {name} {what} on this PC. Connect lets Quota read it to check your limits. Quota never changes it."),
                    )
                } else {
                    ("Not signed in".to_string(), format!("{how} Then choose Connect."))
                };
                return Connector {
                    id,
                    logo: logo_for(id),
                    initial: initial(name),
                    name: (*name).to_string(),
                    label: popup_name(id).to_string(),
                    state,
                    how: how.replace('`', ""),
                    connected: false,
                    link_label,
                    link_url,
                    enabled: false,
                    found,
                    sign_in_label: if found { String::new() } else { sign_in },
                    beta: quota_core::providers::is_beta(id),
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
            let how = connector_how(id, name, p, how).replace('`', "");
            // Renewing is the tool's job: offer its login when Quota can't use the sign-in.
            let needs_sign_in = p.and_then(|p| p.error.as_ref()).is_some_and(|e| matches!(e.kind.as_str(), "auth" | "not_configured"));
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
                enabled: true,
                found,
                sign_in_label: if needs_sign_in { sign_in } else { String::new() },
                beta: quota_core::providers::is_beta(id),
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
    connectors(snap, Some(enabled), &Probe::NONE)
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
        s.apply("grok", "Grok", Err(ProviderError::Unavailable("Grok doesn't share plan usage on Windows yet".into())), H);
        s
    }

    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn footer_and_welcome() {
        assert_eq!(footer(1000, false, Some(1300), 0), "Not checked yet · next in 5m");
        assert_eq!(footer(1000, false, Some(1300), 990), "Updated just now · next in 5m");
        assert_eq!(footer(1000, false, Some(1180), 880), "Updated 2m ago · next in 3m");
        assert_eq!(footer(1000, true, Some(1300), 880), "Updating…");
        assert_eq!(footer(1000, false, None, 880), "Updated 2m ago · paused");
        assert!(!is_welcome(&sample()));
        assert!(is_welcome(&Snapshot::default()), "a new install has not connected anything");
        let mut none = Snapshot::default();
        none.apply("grok", "Grok", Err(ProviderError::Unavailable("x".into())), H);
        assert!(is_welcome(&none));
        assert_eq!(logo_for("grok"), Logo::Grok);
        assert_eq!(initial("Grok"), "G");
    }

    #[test]
    fn connector_states() {
        let yes = |_: &str| true;
        let c = connectors(&sample(), None, &Probe { found: &yes, installed: &yes });
        assert_eq!(c.len(), quota_core::providers::ALL_IDS.len());
        assert_eq!((c[0].name.as_str(), c[0].state.as_str(), c[0].connected), ("Claude Code", "Connected", true));
        assert!(c[0].how.starts_with("Using your Claude Code sign-in"));
        assert_eq!(c[0].link_url, "https://claude.ai/login");
        assert_eq!(c[0].link_label, "Open claude.ai");
        assert!(is_account_link(&c[0].link_url));
        assert!(!is_account_link("https://example.com"));
        assert_eq!((c[2].name.as_str(), c[2].state.as_str()), ("GitHub Copilot", "Not checked yet"));
        assert_eq!((c[3].name.as_str(), c[3].state.as_str()), ("Grok", "Not available"));
        assert_eq!(c[3].link_url, "https://grok.com/");
        assert!(is_account_link(&c[3].link_url));
        assert!(c[3].how.contains("plan usage"), "Grok says why: {}", c[3].how);
    }

    #[test]
    fn nothing_is_read_before_connect() {
        let no = |_: &str| false;
        let yes = |_: &str| true;
        let claude_only = |id: &str| id == "claude";
        let none: Vec<String> = Vec::new();
        let c = connectors(&Snapshot::default(), Some(&none), &Probe { found: &claude_only, installed: &yes });
        assert!(c.iter().all(|c| !c.enabled && !c.connected));
        assert_eq!(c[0].state, "Ready to connect");
        assert!(c[0].how.contains("Connect lets Quota read it"));
        assert_eq!(c[0].sign_in_label, "", "found: no need to sign in");
        assert_eq!((c[1].state.as_str(), c[1].sign_in_label.as_str()), ("Not signed in", "Sign in with Codex"));
        assert_eq!(c[2].sign_in_label, "", "Copilot has no login command");
        let c = connectors(&Snapshot::default(), Some(&none), &Probe { found: &no, installed: &no });
        assert_eq!(c[1].sign_in_label, "", "Codex not installed: no button");
        assert_eq!(sign_in_command("grok"), Some(("grok", &["login"][..])));
    }

    #[test]
    fn home_sections_pinned_running_out_on_track_used_up() {
        let mut snap = Snapshot::default();
        for (id, name, used) in [("claude", "Claude Code", 10.0), ("codex", "Codex", 80.0), ("copilot", "GitHub Copilot", 100.0), ("grok", "Grok", 40.0)] {
            snap.apply(id, name, Ok(vec![limit(id, "Weekly", used, Some(0), Some(7 * 24 * H))]), H);
        }
        let enabled = ids(&["claude", "codex", "copilot", "grok"]);
        let pinned = ids(&["grok"]);
        let q = HomeQuery { pinned: &pinned, ..query() };
        // Pinned first, then running out (20% left), then on track, then used up.
        assert_eq!(home_order(&snap, &enabled, &q), vec!["grok", "codex", "claude", "copilot"]);
        let rows = provider_rows(&snap, &home_order(&snap, &enabled, &q), &q);
        let groups: Vec<_> = rows.iter().map(|r| (r.id.as_str(), r.group)).collect();
        assert_eq!(groups, vec![("grok", 0), ("codex", 1), ("claude", 2), ("copilot", 3)]);
        assert!(rows[0].pinned && !rows[1].pinned);
        assert_eq!(rows[2].plan, "Pro");
        assert_eq!((rows[3].status.as_str(), rows[3].status_tone), ("", 2), "the Used up heading says it");
        assert!(rows[3].a11y.ends_with(". Used up"));
    }

    #[test]
    fn settings_rows() {
        let on = ids(&["claude", "grok"]);
        let t = provider_toggles(&sample(), &on);
        assert_eq!(t.len(), quota_core::providers::ALL_IDS.len(), "one row per provider");
        assert_eq!((t[0].name.as_str(), t[0].state.as_str(), t[0].enabled), ("Claude Code", "Connected", true));
        assert_eq!((t[1].state.as_str(), t[1].enabled), ("Off", false));
        assert_eq!(t[3].state, "Not available", "Grok is on but unusable");
        assert_eq!(toggled(&on, "codex"), vec!["claude", "codex", "grok"], "canonical order");
        assert_eq!(toggled(&on, "claude"), vec!["grok"]);
        assert_eq!(poll_choice(300), (1, String::new()));
        assert_eq!(poll_choice(240).0, -1);
        assert!(poll_choice(240).1.contains("4m"));
    }

    fn query<'a>() -> HomeQuery<'a> {
        HomeQuery { now: H, stale_after: 360, mode: LEFT, timers: REL, low_left: 30.0, hot_left: 10.0, report: None, pinned: &[] }
    }

    #[test]
    fn home_pages_follow_the_menu() {
        let enabled = ids(&["codex", "claude", "grok"]);
        let cards = usage_cards(&sample(), &enabled, &query());
        assert_eq!(cards.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["ChatGPT", "Claude", "Grok"]);
        assert!(cards[0].connected && cards[0].lines[0].header == "Pro");
        assert_eq!(cards[0].lines[0].amount, "82% left");
        assert!((cards[0].lines[0].fill - 0.82).abs() < 1e-6, "the bar shows what is left, like the words");
        assert_eq!(cards[0].lines[0].tone, 0);
        assert_eq!((cards[1].lines[0].label.as_str(), cards[1].lines[0].amount.as_str(), cards[1].lines[1].header.as_str()), ("Session", "50% left", ""));
        assert_eq!(cards[1].lines[1].amount, "80% left");
        assert!(!cards[2].connected && cards[2].error == "Grok doesn't share plan usage on Windows yet");
        assert!(!show_empty(&cards));
        assert!(show_empty(&usage_cards(&Snapshot::default(), &enabled, &query())));
        // Not checked yet is not a problem; a tool that failed is.
        assert_eq!(offline_title(&usage_cards(&Snapshot::default(), &enabled, &query())), "Checking");
        let off: Vec<_> = cards.iter().filter(|c| !c.connected).cloned().collect();
        assert_eq!(offline_title(&off), "Needs attention");
        assert_eq!(level_bands(&[30.0, 10.0]), (30.0, 10.0));
        assert_eq!(level_bands(&[]), (30.0, 10.0));
        // Used mode changes the words and the bar together.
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
    fn home_rows_show_the_tightest_limit() {
        let enabled = ids(&["codex", "claude", "grok"]);
        let rows = provider_rows(&sample(), &enabled, &query());
        // Grok is not connected: no row. Same order and count as the connected cards.
        assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["ChatGPT", "Claude"]);
        let cards = usage_cards(&sample(), &enabled, &query());
        assert_eq!(cards.iter().filter(|c| c.connected).count(), rows.len());
        // Claude: Session is 50% left (tighter than Weekly at 80%), resets at 5h, now is 1h.
        assert!((rows[1].fill - 0.5).abs() < 1e-6);
        // The headline is the number; the line under the name says which limit and when.
        assert_eq!((rows[1].figure.as_str(), rows[1].figure_note.as_str(), rows[1].tone), ("50%", "left", 0));
        assert_eq!(rows[1].detail, "Session · resets in 4h 0m");
        assert_eq!(rows[1].a11y, "Claude, Session · resets in 4h 0m, 50% left");
        assert_eq!(rows[1].status, "", "nothing to report: no status word");
        // 89% used: orange. 95% used: red.
        let mut snap = Snapshot::default();
        snap.apply("codex", "Codex", Ok(vec![limit("codex", "Monthly", 89.0, Some(0), Some(100 * H))]), H);
        snap.apply("claude", "Claude Code", Ok(vec![limit("claude", "Weekly", 95.0, Some(0), None)]), H);
        let rows = provider_rows(&snap, &ids(&["codex", "claude"]), &query());
        assert_eq!((rows[0].tone, rows[1].tone), (1, 2));
        // Under the "Running out" heading the word would repeat it; the reader still hears it.
        assert_eq!((rows[0].status.as_str(), rows[0].status_tone), ("", 1));
        assert!(rows[0].a11y.ends_with(". Running low"), "{}", rows[0].a11y);
        let pinned = ids(&["codex"]);
        let pq = HomeQuery { pinned: &pinned, ..query() };
        let p = &provider_rows(&snap, &ids(&["codex"]), &pq)[0];
        assert_eq!((p.status.as_str(), p.figure.as_str()), ("", "11%"), "pinned: the figure says it");
        // A bar of what is left: 11% left fills 11%, 5% left fills 5%.
        assert!((rows[0].fill - 0.11).abs() < 1e-6 && (rows[1].fill - 0.05).abs() < 1e-6);
        let mut used = query();
        used.mode = UsageMode::Used;
        assert!((provider_rows(&snap, &ids(&["codex"]), &used)[0].fill - 0.89).abs() < 1e-6);
        assert_eq!(rows[1].status_tone, 2);
        assert_eq!(rows[1].figure, "5%");
        let mut gone = Snapshot::default();
        gone.apply("codex", "Codex", Ok(vec![limit("codex", "Monthly", 100.0, Some(0), Some(100 * H))]), H);
        let g = &provider_rows(&gone, &ids(&["codex"]), &query())[0];
        assert_eq!((g.group, g.figure.as_str(), g.detail.as_str()), (3, "0%", "Monthly · back in 4d 3h"));
        assert_eq!(rows[1].detail, "Weekly", "no reset date: just the limit's name");
        // Every window ended: no number to show, and it says why.
        let mut ended = Snapshot::default();
        ended.apply("codex", "Codex", Ok(vec![limit("codex", "Monthly", 40.0, Some(-10 * H), Some(0))]), H);
        let row = &provider_rows(&ended, &ids(&["codex"]), &query())[0];
        assert_eq!((row.fill, row.figure.as_str(), row.detail.as_str()), (0.0, "—", "Window ended · updating"));
        // Dollars keep their unit as the headline.
        let usd = Limit { unit: Unit::Usd, limit: 20.0, used: 5.0, ..limit("openrouter", "Credits", 0.0, None, Some(10 * H)) };
        let mut snap = Snapshot::default();
        snap.apply("openrouter", "OpenRouter", Ok(vec![usd]), H);
        let r = &provider_rows(&snap, &ids(&["openrouter"]), &query())[0];
        assert_eq!((r.figure.as_str(), r.figure_note.as_str()), ("$15.00", "left"));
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
