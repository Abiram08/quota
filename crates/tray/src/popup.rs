//! The Slint popup: created when the tray icon is clicked, dropped (window
//! destroyed) when it closes, so nothing UI-related exists while closed.
//! Rust computes every value (`model.rs`); Slint only displays.

use crate::model::{self, Logo};
use crate::ui;
use quota_core::config::{ResetTimers, Theme, UsageMode};
use quota_core::tokens::Report;
use slint::{ComponentHandle, ModelRc, PhysicalPosition, PhysicalSize, VecModel};
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY,
};

/// GitHub Sponsors page (also in README and .github/FUNDING.yml).
const SPONSOR_URL: &str = "https://github.com/sponsors/Abiram08";

thread_local! {
    static POPUP: RefCell<Option<ui::Popup>> = const { RefCell::new(None) };
    static LAST_CLOSED: Cell<Option<Instant>> = const { Cell::new(None) };
    static ANCHOR: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
    static COPIED: Cell<bool> = const { Cell::new(false) };
    /// Benchmark: keep the popup open when it loses focus.
    static BENCH: Cell<bool> = const { Cell::new(false) };
    static FRAMES: Cell<u32> = const { Cell::new(0) };
}

pub fn set_bench(on: bool) {
    BENCH.with(|b| b.set(on));
}

/// Frames rendered so far (benchmark: "first frame done").
pub fn frame_count() -> u32 {
    FRAMES.with(|f| f.get())
}

pub fn is_open() -> bool {
    POPUP.with(|p| p.borrow().is_some())
}

/// Opens the popup, or closes it if open. A click that itself made the
/// popup lose focus (and close) does not immediately reopen it.
pub fn toggle() {
    if is_open() {
        close();
        return;
    }
    let just_closed = LAST_CLOSED.with(|c| c.get()).is_some_and(|t| t.elapsed() < Duration::from_millis(400));
    if !just_closed {
        open_now();
    }
}

thread_local! {
    /// The popup was opened only to ask about quitting, so Cancel closes it.
    static QUIT_ONLY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Quit from the tray menu: ask in the popup, opening it if needed.
pub fn ask_quit() {
    let was_open = is_open();
    if !was_open {
        open_now();
    }
    QUIT_ONLY.with(|q| q.set(!was_open));
    POPUP.with(|p| {
        if let Some(ui) = p.borrow().as_ref() {
            ui.set_menu_open(false);
            ui.set_quit_only(!was_open);
            ui.set_quit_open(true);
        }
    });
    slint::Timer::single_shot(Duration::ZERO, relayout);
}

pub fn close() {
    // Take it out first so nothing re-enters a borrowed popup.
    let ui = POPUP.with(|p| p.borrow_mut().take());
    if let Some(ui) = ui {
        let _ = ui.hide();
        drop(ui); // destroys the window
        LAST_CLOSED.with(|c| c.set(Some(Instant::now())));
        crate::trim_working_set();
    }
}

fn to_ui_logo(l: Logo) -> ui::Logo {
    match l {
        Logo::None => ui::Logo::None,
        Logo::Claude => ui::Logo::Claude,
        Logo::OpenAi => ui::Logo::Openai,
        Logo::Copilot => ui::Logo::Copilot,
        Logo::OpenRouter => ui::Logo::Openrouter,
        Logo::Grok => ui::Logo::Grok,
        Logo::Gemini => ui::Logo::Gemini,
        Logo::OpenCode => ui::Logo::Opencode,
        Logo::Zai => ui::Logo::Zai,
        Logo::Kimi => ui::Logo::Kimi,
        Logo::MiniMax => ui::Logo::Minimax,
        Logo::CommandCode => ui::Logo::Commandcode,
        Logo::DeepSeek => ui::Logo::Deepseek,
    }
}

fn model_rc<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn to_ui_cards(cards: &[model::UsageCard]) -> ModelRc<ui::UsageCardData> {
    model_rc(
        cards
            .iter()
            .map(|c| ui::UsageCardData {
                logo: to_ui_logo(c.logo),
                initial: c.initial.as_str().into(),
                name: c.name.as_str().into(),
                stale: c.stale,
                error: c.error.as_str().into(),
                hint: c.hint.as_str().into(),
                connected: c.connected,
                lines: model_rc(
                    c.lines
                        .iter()
                        .map(|l| ui::UsageLineData {
                            header: l.header.as_str().into(),
                            label: l.label.as_str().into(),
                            kind: l.kind,
                            fill: l.fill as f32,
                            amount: l.amount.as_str().into(),
                            reset: l.reset.as_str().into(),
                            tone: l.tone,
                            copy: l.copy.as_str().into(),
                            a11y: l.a11y.as_str().into(),
                        })
                        .collect(),
                ),
            })
            .collect(),
    )
}

fn to_ui_rows(rows: &[model::ProviderRow]) -> ModelRc<ui::ProviderRowData> {
    model_rc(
        rows
            .iter()
            .map(|r| ui::ProviderRowData {
                logo: to_ui_logo(r.logo),
                initial: r.initial.as_str().into(),
                name: r.name.as_str().into(),
                fill: r.fill as f32,
                figure: r.figure.as_str().into(),
                figure_note: r.figure_note.as_str().into(),
                detail: r.detail.as_str().into(),
                tone: r.tone,
                status: r.status.as_str().into(),
                status_tone: r.status_tone,
                a11y: r.a11y.as_str().into(),
                id: r.id.as_str().into(),
                plan: r.plan.as_str().into(),
                group: r.group,
                pinned: r.pinned,
                beta: r.beta,
            })
            .collect(),
    )
}

/// Light or dark after resolving "System".
/// Effective DPI of a monitor as a scale factor (1.25 at 125%).
fn monitor_scale(mon: windows_sys::Win32::Graphics::Gdi::HMONITOR) -> Option<f32> {
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    let (mut x, mut y) = (0u32, 0u32);
    let ok = unsafe { GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut x, &mut y) } == 0;
    (ok && x > 0).then(|| x as f32 / 96.0)
}

/// The popup's native window, once it exists.
fn hwnd(ui: &ui::Popup) -> Option<windows_sys::Win32::Foundation::HWND> {
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use slint::winit_030::WinitWindowAccessor;
    ui.window()
        .with_winit_window(|w| match w.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(h) => Some(h.hwnd.get() as windows_sys::Win32::Foundation::HWND),
            _ => None,
        })
        .flatten()
}

/// Brings the popup to the front with the keyboard focus, if it is not.
fn focus(ui: &ui::Popup) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};
    if let Some(h) = hwnd(ui) {
        unsafe {
            if GetForegroundWindow() != h {
                SetForegroundWindow(h);
            }
            // The keys go to the popup, not to the hidden tray window that owns it.
            if GetForegroundWindow() == h && GetFocus() != h {
                SetFocus(h);
            }
        }
    }
}

/// Rounded corners, shadow and a border in the current theme's colour.
fn apply_chrome(ui: &ui::Popup) {
    if let Some(h) = hwnd(ui) {
        let c = ui.global::<ui::Theme>().get_control_edge();
        crate::sys::style_popup(h, [c.red(), c.green(), c.blue()]);
    }
}

pub fn is_dark(theme: Theme) -> bool {
    match theme {
        Theme::Dark => true,
        Theme::Light => false,
        Theme::System => !crate::sys::apps_are_light(),
    }
}

/// Everything `fill` reads besides the snapshot.
pub struct FillArgs<'a> {
    pub now: i64,
    pub theme: Theme,
    pub footer: &'a str,
    /// Twice the poll interval: older data is shown as stale.
    pub stale_after: i64,
    /// Providers turned on in Settings, in order.
    pub enabled: &'a [String],
    /// Providers pinned to the top.
    pub pinned: &'a [String],
    pub notify: bool,
    pub poll_secs: u64,
    pub autostart: bool,
    pub usage_mode: UsageMode,
    pub reset_timers: ResetTimers,
    /// Notification thresholds: running-out, then red.
    pub low_left: f64,
    pub hot_left: f64,
}

/// Fills every property from the snapshot. `report` is the token scan
/// (None until the first scan finishes).
pub fn fill(ui: &ui::Popup, snap: &quota_core::snapshot::Snapshot, a: &FillArgs, report: Option<&Report>) {
    let t = ui.global::<ui::Theme>();
    t.set_dark(is_dark(a.theme));
    t.set_reduce_motion(crate::sys::reduce_motion());
    apply_chrome(ui);
    let q = model::HomeQuery {
        now: a.now,
        stale_after: a.stale_after,
        mode: a.usage_mode,
        timers: a.reset_timers,
        low_left: a.low_left,
        hot_left: a.hot_left,
        report,
        pinned: a.pinned,
    };
    let order = model::home_order(snap, a.enabled, &q);
    let cards = model::usage_cards(snap, &order, &q);
    ui.set_show_empty(model::show_empty(&cards));
    // Connected providers get a card each; the rest share one card.
    let (on, off): (Vec<model::UsageCard>, Vec<model::UsageCard>) = cards.iter().cloned().partition(|c| c.connected);
    ui.set_cards(to_ui_cards(&on));
    ui.set_offline(to_ui_cards(&off));
    ui.set_offline_title(model::offline_title(&off).into());
    ui.set_rows(to_ui_rows(&model::provider_rows(snap, &order, &q)));
    ui.set_app_version(env!("CARGO_PKG_VERSION").into());
    let found = |id: &str| quota_core::providers::detect::sign_in_found(id);
    let installed = |program: &str| crate::on_path(program);
    let connectors = model::connectors(snap, Some(a.enabled), &model::Probe { found: &found, installed: &installed });
    ui.set_welcome(model::is_welcome(snap));
    ui.set_connect_summary(
        format!("{} of {} connected", connectors.iter().filter(|c| c.connected).count(), connectors.len()).into(),
    );
    ui.set_connectors(model_rc(
        connectors
            .iter()
            .map(|c| ui::ConnectorData {
                logo: to_ui_logo(c.logo),
                initial: c.initial.as_str().into(),
                name: c.name.as_str().into(),
                label: c.label.as_str().into(),
                state: c.state.as_str().into(),
                how: c.how.as_str().into(),
                connected: c.connected,
                link_label: c.link_label.as_str().into(),
                link_url: c.link_url.as_str().into(),
                id: c.id.into(),
                enabled: c.enabled,
                found: c.found,
                sign_in_label: c.sign_in_label.as_str().into(),
                beta: c.beta,
            })
            .collect(),
    ));
    ui.set_footer(a.footer.into());
    ui.set_theme_label(a.theme.label().into());
    // Settings page.
    ui.set_autostart(a.autostart);
    ui.set_notify(a.notify);
    ui.set_theme_index(model::theme_index(a.theme));
    ui.set_usage_index(match a.usage_mode {
        UsageMode::Left => 0,
        UsageMode::Used => 1,
    });
    ui.set_reset_index(match a.reset_timers {
        ResetTimers::Relative => 0,
        ResetTimers::Absolute => 1,
    });
    let (poll_index, poll_note) = model::poll_choice(a.poll_secs);
    ui.set_poll_index(poll_index);
    ui.set_poll_note(poll_note.into());
    ui.set_provider_toggles(model_rc(
        model::provider_toggles(snap, a.enabled)
            .iter()
            .map(|p| ui::ProviderToggleData {
                logo: to_ui_logo(p.logo),
                initial: p.initial.as_str().into(),
                name: p.name.as_str().into(),
                state: p.state.as_str().into(),
                enabled: p.enabled,
            })
            .collect(),
    ));
}

fn fill_live(ui: &ui::Popup) {
    let now = quota_core::time::now();
    let fetched_at = crate::with_snapshot(|s| s.fetched_at).unwrap_or(0);
    let mut footer = model::footer(now, crate::is_refreshing(), crate::next_update_at(), fetched_at);
    if COPIED.with(|c| c.get()) {
        footer = format!("Copied · {footer}");
    }
    let cfg = crate::config();
    let (low_left, hot_left) = model::level_bands(&cfg.notifications.thresholds_percent_left);
    let args = FillArgs {
        now,
        theme: crate::theme(),
        footer: &footer,
        stale_after: 2 * crate::poll_secs(),
        enabled: &cfg.enabled_providers,
        pinned: &cfg.pinned_providers,
        notify: cfg.notifications.enabled,
        poll_secs: cfg.poll_interval_secs,
        autostart: crate::sys::autostart_enabled(),
        usage_mode: cfg.usage_mode,
        reset_timers: cfg.reset_timers,
        low_left,
        hot_left,
    };
    let empty = quota_core::snapshot::Snapshot::default();
    // Shared borrows: the token report and the snapshot can be read together.
    crate::with_tokens(|report| {
        if crate::with_snapshot(|s| fill(ui, s, &args, report)).is_none() {
            fill(ui, &empty, &args, report);
        }
    });
}

/// Where the popup opens from: the tray icon, like the clock and volume
/// flyouts, whether it was opened by a click, the Start menu shortcut or
/// the installer. Physical screen pixels.
fn tray_anchor() -> (i32, i32) {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::Shell::{Shell_NotifyIconGetRect, NOTIFYICONIDENTIFIER};
    unsafe {
        let mut id: NOTIFYICONIDENTIFIER = std::mem::zeroed();
        id.cbSize = std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32;
        id.hWnd = crate::main_hwnd();
        id.uID = crate::ICON_UID;
        let mut r: RECT = std::mem::zeroed();
        if !id.hWnd.is_null() && Shell_NotifyIconGetRect(&id, &mut r) == 0 && r.right > r.left {
            return ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        }
        // No rect: the icon is hidden in the ^ overflow, or the taskbar
        // auto-hides. Use the notification-area corner of the main screen
        // (where the taskbar is: bottom, top or a side).
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY), &mut mi);
        let (w, m) = (mi.rcWork, mi.rcMonitor);
        let x = if w.left > m.left { w.left } else { w.right };
        let y = if w.top > m.top { w.top } else { w.bottom };
        (x, y)
    }
}

/// Sizes the window to its content and places it at the taskbar corner of
/// the monitor holding the tray icon (any taskbar edge, any DPI).
fn place(ui: &ui::Popup) {
    let (ax, ay) = ANCHOR.with(|a| a.get());
    unsafe {
        let mon = MonitorFromPoint(POINT { x: ax, y: ay }, MONITOR_DEFAULTTONEAREST);
        // The target monitor's own scale. Before the window exists Slint
        // reports 1.0, which put the popup partly off-screen at 125%+.
        let scale = monitor_scale(mon).unwrap_or_else(|| ui.window().scale_factor());
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(mon, &mut mi);
        let work = mi.rcWork;
        let margin = (12.0 * scale) as i32;
        // Cap the body so the popup always fits the work area.
        let avail_logical = ((work.bottom - work.top - 2 * margin) as f32 / scale).max(200.0);
        // The view switch and the footer sit outside the scrolling body.
        ui.set_window_limit(avail_logical);
        ui.set_max_body_height((avail_logical - 120.0).max(160.0));
        let width = ui.global::<ui::Theme>().get_popup_width();
        let h_logical = ui.get_content_height().min(avail_logical);
        let (w, h) = ((width * scale).round() as i32, (h_logical * scale).round() as i32);
        // Physical pixels from the monitor's own scale: a logical size set
        // before Windows applies the DPI comes out unscaled (380 physical at
        // 125%), which clipped the content on the right. One fixed width on
        // every page; only the height follows the content.
        ui.window().set_size(PhysicalSize::new(w as u32, h as u32));
        let x = (ax - w / 2).clamp(work.left + margin, (work.right - w - margin).max(work.left + margin));
        let below_middle = ay > (work.top + work.bottom) / 2;
        let y = if below_middle { work.bottom - h - margin } else { work.top + margin };
        ui.window().set_position(PhysicalPosition::new(x, y));
    }
}

fn connect_seen_path() -> Option<std::path::PathBuf> {
    quota_core::paths::data_dir().map(|d| d.join("connect.seen"))
}

fn intro_seen_path() -> Option<std::path::PathBuf> {
    quota_core::paths::data_dir().map(|d| d.join("intro.seen"))
}

fn intro_seen() -> bool {
    intro_seen_path().is_some_and(|p| p.is_file())
}

fn mark_intro_seen() {
    let Some(path) = intro_seen_path() else { return };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&path, b"");
}

/// The one-time splash before Connect an account on a new install.
fn should_show_intro() -> bool {
    if !crate::config().experiments.onboarding_auto_connect() {
        return false;
    }
    !intro_seen() && !connect_page_seen()
}

/// True once this install has shown the welcome or Connect an account.
pub fn onboarding_seen() -> bool {
    intro_seen() || connect_page_seen()
}

fn connect_page_seen() -> bool {
    connect_seen_path().is_some_and(|p| p.is_file())
}

fn mark_connect_seen() {
    let Some(path) = connect_seen_path() else { return };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&path, b"");
}

/// Connect an account is the first page of a new install, and every open
/// until something is connected. After the user leaves that page, later
/// opens with a connected tool start on the limits.
fn should_open_connect() -> bool {
    if !crate::config().experiments.onboarding_auto_connect() {
        return false;
    }
    if !connect_page_seen() {
        return true;
    }
    crate::with_snapshot(model::is_welcome).unwrap_or(true)
}

/// Opens Connect an account once, when this install has never shown it.
pub fn open_first_run() {
    if !connect_page_seen() && crate::config().experiments.onboarding_auto_connect() {
        open_now();
    }
}

pub fn open_now() {
    ANCHOR.with(|a| a.set(tray_anchor()));
    COPIED.with(|c| c.set(false));
    let Ok(ui) = ui::Popup::new() else { return };
    fill_live(&ui);
    if should_show_intro() {
        ui.set_intro_open(true);
    } else if should_open_connect() {
        ui.set_connect_open(true);
    }

    ui.on_intro_finished({
        let ui_weak = ui.as_weak();
        move || {
            mark_intro_seen();
            let Some(ui) = ui_weak.upgrade() else { return };
            ui.set_intro_open(false);
            if should_open_connect() {
                ui.set_connect_open(true);
            }
            slint::Timer::single_shot(Duration::ZERO, relayout);
        }
    });
    ui.on_connect_opened(refresh);
    ui.on_connect_dismissed(mark_connect_seen);
    ui.on_check_again(crate::refresh_now);
    ui.on_toggle_pin(|id| crate::toggle_pin(&id));
    ui.on_connect_provider(|id| crate::set_connected(&id, true));
    ui.on_disconnect_provider(|id| crate::set_connected(&id, false));
    ui.on_sign_in(|id| crate::run_sign_in(&id));
    ui.on_refresh(crate::refresh_now);
    ui.on_open_link(|url| {
        let url = url.to_string();
        // Only the known sign-in pages (model::ACCOUNT_LINKS). The click never sends Quota anywhere else.
        if model::is_account_link(&url) {
            crate::sys::shell_open(None, std::path::Path::new(&url));
        }
    });
    ui.on_cycle_theme(crate::cycle_theme);
    ui.on_quit_confirmed(|| {
        // Defer: never destroy the window from inside its own callback.
        slint::Timer::single_shot(Duration::ZERO, || {
            close();
            crate::quit();
        });
    });
    ui.on_quit_cancelled(|| {
        if QUIT_ONLY.with(|q| q.replace(false)) {
            slint::Timer::single_shot(Duration::ZERO, close);
        } else {
            POPUP.with(|p| {
                if let Some(ui) = p.borrow().as_ref() {
                    ui.set_quit_open(false);
                }
            });
            slint::Timer::single_shot(Duration::ZERO, relayout);
        }
    });
    ui.on_close_popup(|| {
        // Defer: never destroy the window from inside its own callback.
        slint::Timer::single_shot(Duration::ZERO, close);
    });
    ui.on_copy_reset(copy_line);
    ui.on_settings_opened(refresh);
    ui.on_toggle_autostart(|| {
        crate::sys::set_autostart(!crate::sys::autostart_enabled());
        refresh();
    });
    ui.on_toggle_notify(|| crate::set_notifications(!crate::config().notifications.enabled));
    ui.on_theme_selected(|i| {
        use quota_core::config::Theme;
        crate::set_theme([Theme::System, Theme::Light, Theme::Dark][i.clamp(0, 2) as usize]);
    });
    ui.on_usage_selected(|i| crate::set_usage_mode(if i == 1 { UsageMode::Used } else { UsageMode::Left }));
    ui.on_reset_selected(|i| crate::set_reset_timers(if i == 1 { ResetTimers::Absolute } else { ResetTimers::Relative }));
    ui.on_poll_selected(|i| {
        if let Some(secs) = model::POLL_CHOICES.get(i.max(0) as usize) {
            crate::set_poll_secs(*secs);
        }
    });
    ui.on_toggle_provider(|i| {
        if let Some(id) = quota_core::providers::ALL_IDS.get(i.max(0) as usize) {
            crate::toggle_provider(id);
        }
    });
    ui.on_open_config(crate::open_config);
    // A row opened or closed, or a page changed: fit the window to it.
    ui.on_resized(|| slint::Timer::single_shot(Duration::ZERO, relayout));
    ui.on_open_sponsor(|| {
        // Opens the browser; Quota itself makes no network request.
        crate::sys::shell_open(None, std::path::Path::new(SPONSOR_URL));
    });

    // Close on click-away (focus lost), except while benchmarking.
    {
        use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
        ui.window().on_winit_window_event(|_, ev| {
            match ev {
                winit::event::WindowEvent::Focused(false) if !BENCH.with(|b| b.get()) => {
                    slint::Timer::single_shot(Duration::ZERO, close);
                }
                // Esc goes back or closes, even when a press has moved
                // Slint's focus off its key handler.
                winit::event::WindowEvent::KeyboardInput { event, .. }
                    if event.logical_key == winit::keyboard::Key::Named(winit::keyboard::NamedKey::Escape) =>
                {
                    if event.state.is_pressed() && !event.repeat {
                        slint::Timer::single_shot(Duration::ZERO, || {
                            POPUP.with(|p| {
                                if let Some(ui) = p.borrow().as_ref() {
                                    ui.invoke_escape();
                                }
                            })
                        });
                    }
                    return EventResult::PreventDefault;
                }
                // Activated by a click after opening without the focus.
                winit::event::WindowEvent::Focused(true) => {
                    slint::Timer::single_shot(Duration::ZERO, || {
                        POPUP.with(|p| {
                            if let Some(ui) = p.borrow().as_ref() {
                                focus(ui);
                            }
                        })
                    });
                }
                // The DPI arrived or changed: keep the fixed width at the new scale.
                winit::event::WindowEvent::ScaleFactorChanged { .. } => {
                    slint::Timer::single_shot(Duration::ZERO, || {
                        POPUP.with(|p| {
                            if let Some(ui) = p.borrow().as_ref() {
                                place(ui);
                            }
                        })
                    });
                }
                // Slint draws while handling RedrawRequested, right after this
                // callback. A zero timer runs once that frame is done. (The
                // rendering notifier is not supported by the software renderer.)
                winit::event::WindowEvent::RedrawRequested => {
                    slint::Timer::single_shot(Duration::ZERO, || FRAMES.with(|f| f.set(f.get().wrapping_add(1))));
                }
                _ => {}
            }
            EventResult::Propagate
        });
    }
    place(&ui);
    let _ = ui.show();
    place(&ui); // the window now exists: apply the final position
    apply_chrome(&ui);
    // Showing a window does not always focus it: after a tray click Windows
    // can leave the taskbar in front, and then a click elsewhere never
    // closes the popup. The tray click lets Quota take the focus.
    // From the ^ overflow panel, the panel takes the focus back as it
    // closes, so try again while it goes.
    focus(&ui);
    for ms in [150, 350, 700] {
        slint::Timer::single_shot(Duration::from_millis(ms), || {
            POPUP.with(|p| {
                if let Some(ui) = p.borrow().as_ref() {
                    focus(ui);
                }
            })
        });
    }
    ui.set_shown(true); // starts the fade/slide-in
    POPUP.with(|p| *p.borrow_mut() = Some(ui));
}

/// Fits an open popup to its content again, without re-reading data.
fn relayout() {
    POPUP.with(|p| {
        if let Some(ui) = p.borrow().as_ref() {
            place(ui);
        }
    });
}

/// Re-fills an open popup (new data, theme, countdown). No-op when closed.
pub fn refresh() {
    POPUP.with(|p| {
        if let Some(ui) = p.borrow().as_ref() {
            fill_live(ui);
            place(ui);
        }
    });
}

fn copy_line(text: slint::SharedString) {
    let text = text.to_string();
    if text.is_empty() || !crate::sys::copy_text(crate::main_hwnd(), &text) {
        return;
    }
    COPIED.with(|c| c.set(true));
    refresh();
    slint::Timer::single_shot(Duration::from_millis(1500), || {
        COPIED.with(|c| c.set(false));
        refresh();
    });
}

/// `quota-tray --preview <out.bmp> [--light|--dark] [--scale S]` and one of
/// `--open --settings --connect --welcome --menu --about`: renders the
/// popup off-screen with the software renderer.
pub fn render_preview(
    snap: &quota_core::snapshot::Snapshot,
    out: &std::path::Path,
    theme: Theme,
    scale: f32,
) -> Result<(), String> {
    let window = crate::preview::install(scale).ok_or("could not install the preview platform")?;
    let (cfg, _) = quota_core::config::Config::load();
    let ui = ui::Popup::new().map_err(|e| e.to_string())?;
    // Previews show the whole page (no screen to fit, so no scrolling).
    ui.set_window_limit(4000.0);
    ui.set_max_body_height(4000.0);
    let welcome = std::env::args().any(|a| a == "--welcome");
    // --open: the first row, opened.
    if std::env::args().any(|a| a == "--open") {
        ui.set_open_row(0);
    }
    ui.set_settings_open(std::env::args().any(|a| a == "--settings"));
    ui.set_menu_open(std::env::args().any(|a| a == "--menu"));
    ui.set_about_open(std::env::args().any(|a| a == "--about"));
    ui.set_quit_open(std::env::args().any(|a| a == "--quit"));
    ui.set_quit_only(std::env::args().any(|a| a == "--quit"));
    // --intro: the first-run welcome, shown before Add account.
    ui.set_intro_open(std::env::args().any(|a| a == "--intro"));
    ui.set_connect_open(std::env::args().any(|a| a == "--connect"));
    // Show the sign-in link in the connect preview. The running app stays closed.
    if std::env::args().any(|a| a == "--connect") {
        ui.set_connect_start(0);
    }
    // --welcome: the first-run state, with every provider not signed in.
    let first_run = {
        let mut s = quota_core::snapshot::Snapshot::default();
        for (id, name) in [("claude", "Claude Code"), ("codex", "Codex"), ("copilot", "GitHub Copilot"), ("grok", "Grok")] {
            s.apply(id, name, Err(quota_core::ProviderError::NotConfigured("not signed in".into())), 0);
        }
        s
    };
    let snap = if welcome { &first_run } else { snap };
    let now = quota_core::time::now();
    let footer = model::footer(now, false, Some(now + 300), now - 120);
    let report = quota_core::tokens::scan(now);
    let (low_left, hot_left) = model::level_bands(&cfg.notifications.thresholds_percent_left);
    let args = FillArgs {
        now,
        theme,
        footer: &footer,
        stale_after: 360,
        enabled: &cfg.enabled_providers,
        pinned: &cfg.pinned_providers,
        notify: cfg.notifications.enabled,
        poll_secs: cfg.poll_interval_secs,
        autostart: crate::sys::autostart_enabled(),
        usage_mode: cfg.usage_mode,
        reset_timers: cfg.reset_timers,
        low_left,
        hot_left,
    };
    fill(&ui, snap, &args, Some(&report));
    ui.global::<ui::Theme>().set_reduce_motion(true);
    ui.set_still(true);
    ui.set_shown(true);
    ui.show().map_err(|e| e.to_string())?;
    let width = ui.global::<ui::Theme>().get_popup_width();
    let h = ui.get_content_height();
    let size = PhysicalSize::new((width * scale).round() as u32, (h * scale).round() as u32);
    crate::preview::capture(&window, size, out).map_err(|e| e.to_string())
}
