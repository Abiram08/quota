//! `quota-tray --doctor`: machine-readable health for agents and CI (pstack verify).

use quota_core::config::Config;
use quota_core::providers::detect;
use quota_core::snapshot::Snapshot;
use quota_core::time;
use serde::Serialize;

#[derive(Serialize)]
struct Doctor {
    quota_version: &'static str,
    config_warning: Option<String>,
    poll_interval_secs: u64,
    token_scan_interval_secs: u64,
    experiments: quota_core::config::Experiments,
    paths: Paths,
    snapshot: SnapshotSummary,
    tools: Vec<ToolRow>,
    accounts: Vec<AccountRow>,
}

#[derive(Serialize)]
struct Paths {
    config: Option<String>,
    data: Option<String>,
    snapshot: Option<String>,
}

#[derive(Serialize)]
struct SnapshotSummary {
    provider_count: usize,
    connected_count: usize,
    stale_count: usize,
    age_secs: Option<i64>,
}

#[derive(Serialize)]
struct ToolRow {
    id: &'static str,
    name: &'static str,
    installed: bool,
    metered: bool,
    status: &'static str,
}

#[derive(Serialize)]
struct AccountRow {
    id: String,
    name: String,
    connected: bool,
    state: String,
    kind: Option<String>,
}

pub fn run_stdout() -> i32 {
    let doc = build();
    match serde_json::to_string_pretty(&doc) {
        Ok(json) => {
            println!("{json}");
            0
        }
        Err(e) => {
            eprintln!("doctor: {e}");
            1
        }
    }
}

fn build() -> Doctor {
    let (cfg, config_warning) = Config::load();
    let snap = Snapshot::load_or_default();
    let now = time::now();
    let age_secs = (snap.fetched_at > 0).then(|| now.saturating_sub(snap.fetched_at));
    let connected = snap.providers.iter().filter(|p| !p.is_unavailable()).count();
    let stale = snap.providers.iter().filter(|p| p.stale).count();
    let tools = detect::scan()
        .into_iter()
        .map(|t| ToolRow {
            id: t.id,
            name: t.name,
            installed: t.installed,
            metered: t.provider.is_some(),
            status: t.status(),
        })
        .collect();
    let accounts = crate::model::connectors(&snap, Some(&cfg.enabled_providers))
        .into_iter()
        .map(|c| AccountRow {
            id: c.id.to_string(),
            name: c.name,
            connected: c.connected,
            state: c.state,
            kind: snap.provider(c.id).and_then(|p| p.error.as_ref()).map(|e| e.kind.clone()),
        })
        .collect();
    Doctor {
        quota_version: env!("CARGO_PKG_VERSION"),
        config_warning,
        poll_interval_secs: cfg.poll_interval_secs,
        token_scan_interval_secs: cfg.token_scan_interval_secs,
        experiments: cfg.experiments,
        paths: Paths {
            config: quota_core::paths::config_file().map(|p| p.display().to_string()),
            data: quota_core::paths::data_dir().map(|p| p.display().to_string()),
            snapshot: quota_core::paths::snapshot_file().map(|p| p.display().to_string()),
        },
        snapshot: SnapshotSummary {
            provider_count: snap.providers.len(),
            connected_count: connected,
            stale_count: stale,
            age_secs,
        },
        tools,
        accounts,
    }
}