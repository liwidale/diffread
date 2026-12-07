use crate::agents::{AGENTS, AgentSpec, install_agent, is_agent_configured, is_agent_installed};
use crate::config::Config;
use crate::service;
use crate::telemetry::DashboardSnapshot;
use serde::Serialize;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckLevel {
    Ok,
    Warn,
    Fail,
}

#[derive(Debug, Clone, Serialize)]
pub struct DoctorCheck {
    pub name: String,
    pub level: CheckLevel,
    pub detail: String,
    pub fix_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DoctorReport {
    pub healthy: bool,
    pub checks: Vec<DoctorCheck>,
    pub unconfigured_agent_ids: Vec<String>,
    pub needs_service: bool,
}

pub async fn run_diagnostics(cfg: &Config) -> DoctorReport {
    let mut checks = Vec::new();
    let mut unconfigured_agent_ids = Vec::new();

    let svc = service::status(cfg).await;
    let needs_service = !svc.healthy || !svc.installed;

    if svc.healthy {
        checks.push(DoctorCheck {
            name: "Local proxy".into(),
            level: CheckLevel::Ok,
            detail: format!("responding at {}", svc.endpoint),
            fix_hint: None,
        });
    } else {
        checks.push(DoctorCheck {
            name: "Local proxy".into(),
            level: CheckLevel::Fail,
            detail: format!("not running on {}", svc.endpoint),
            fix_hint: Some("Start with `diffread service install` or `diffread proxy`".into()),
        });
    }

    if svc.installed {
        checks.push(DoctorCheck {
            name: "Login autostart".into(),
            level: CheckLevel::Ok,
            detail: "background service starts automatically on sign-in".into(),
            fix_hint: None,
        });
    } else {
        checks.push(DoctorCheck {
            name: "Login autostart".into(),
            level: CheckLevel::Warn,
            detail: "not installed (Desktop apps require the proxy running)".into(),
            fix_hint: Some("Install with `diffread service install`".into()),
        });
    }

    if svc.healthy
        && let Some(snap) = fetch_snapshot(cfg).await
    {
        if snap.paused {
            checks.push(DoctorCheck {
                name: "Deduplication mode".into(),
                level: CheckLevel::Warn,
                detail: "paused (passing all file reads through untouched)".into(),
                fix_hint: Some("Resume with `diffread resume` or in the web dashboard".into()),
            });
        } else {
            checks.push(DoctorCheck {
                name: "Deduplication mode".into(),
                level: CheckLevel::Ok,
                detail: format!(
                    "active ({} preset, {} reads observed, {} KV breaks)",
                    cfg.active_preset_name(),
                    snap.total_reads,
                    snap.kv_prefix_breaks
                ),
                fix_hint: None,
            });
        }
    }

    let installed_agents: Vec<&'static AgentSpec> =
        AGENTS.iter().filter(|a| is_agent_installed(a)).collect();
    if installed_agents.is_empty() {
        checks.push(DoctorCheck {
            name: "Detected agents".into(),
            level: CheckLevel::Warn,
            detail: "no coding agents found on PATH or standard config folders".into(),
            fix_hint: Some("Run `diffread -- <your-agent>` or `diffread setup`".into()),
        });
    } else {
        for spec in &installed_agents {
            if is_agent_configured(spec) {
                checks.push(DoctorCheck {
                    name: format!("Agent: {}", spec.display_name),
                    level: CheckLevel::Ok,
                    detail: format!("configured ({})", spec.mode.label()),
                    fix_hint: None,
                });
            } else {
                unconfigured_agent_ids.push(spec.id.to_string());
                checks.push(DoctorCheck {
                    name: format!("Agent: {}", spec.display_name),
                    level: CheckLevel::Warn,
                    detail: "detected on this machine, not yet routed through DiffRead".into(),
                    fix_hint: Some(format!("Configure with `diffread setup {}`", spec.id)),
                });
            }
        }
    }

    let upstream_ok = check_upstream_tls().await;
    if upstream_ok {
        checks.push(DoctorCheck {
            name: "Outbound API TLS".into(),
            level: CheckLevel::Ok,
            detail: "can reach upstream LLM endpoints over HTTPS".into(),
            fix_hint: None,
        });
    } else {
        checks.push(DoctorCheck {
            name: "Outbound API TLS".into(),
            level: CheckLevel::Warn,
            detail: "could not reach upstream HTTPS endpoints (offline or firewall)".into(),
            fix_hint: Some(
                "Check internet connectivity or custom [upstreams] in config.toml".into(),
            ),
        });
    }

    let healthy = checks.iter().all(|c| c.level == CheckLevel::Ok);
    DoctorReport {
        healthy,
        checks,
        unconfigured_agent_ids,
        needs_service,
    }
}

pub async fn auto_fix(cfg: &Config, report: &DoctorReport) -> Vec<String> {
    let mut actions = Vec::new();
    for id in &report.unconfigured_agent_ids {
        if let Some(spec) = crate::agents::find_agent(id) {
            match install_agent(spec, cfg) {
                Ok(res) => actions.push(format!("{}: {}", res.agent_id, res.summary)),
                Err(e) => actions.push(format!("{id}: failed ({e})")),
            }
        }
    }
    if report.needs_service {
        match service::install_and_start(cfg).await {
            Ok(msg) => actions.push(format!("service: {msg}")),
            Err(e) => actions.push(format!("service: failed ({e})")),
        }
    }
    actions
}

async fn fetch_snapshot(cfg: &Config) -> Option<DashboardSnapshot> {
    let url = format!("{}/_diffread/api/state", cfg.base_url());
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(500))
        .build()
        .ok()?;
    client.get(url).send().await.ok()?.json().await.ok()
}

async fn check_upstream_tls() -> bool {
    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
    else {
        return false;
    };
    // Any HTTP status (even 401/404) confirms DNS + TLS handshake succeeded.
    client
        .head("https://api.anthropic.com")
        .send()
        .await
        .is_ok()
        || client.head("https://api.openai.com").send().await.is_ok()
}
