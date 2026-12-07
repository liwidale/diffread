use crate::agents::{AGENTS, AgentSpec, install_agent, is_agent_configured, is_agent_installed};
use crate::config::Config;
use crate::service;
use crate::telemetry::DashboardSnapshot;
use serde::Serialize;
use serde_json::Value;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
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
                if spec.hook_supported {
                    match probe_installed_hook(spec.id) {
                        HookProbeResult::Ok => {
                            checks.push(DoctorCheck {
                                name: format!("Agent: {}", spec.display_name),
                                level: CheckLevel::Ok,
                                detail: format!(
                                    "configured ({}) · hook probe ok",
                                    spec.mode.label()
                                ),
                                fix_hint: None,
                            });
                        }
                        HookProbeResult::Skipped => {
                            checks.push(DoctorCheck {
                                name: format!("Agent: {}", spec.display_name),
                                level: CheckLevel::Ok,
                                detail: format!("configured ({})", spec.mode.label()),
                                fix_hint: None,
                            });
                        }
                        HookProbeResult::Failed(reason) => {
                            unconfigured_agent_ids.push(spec.id.to_string());
                            checks.push(DoctorCheck {
                                name: format!("Agent: {}", spec.display_name),
                                level: CheckLevel::Warn,
                                detail: format!("configured, but hook probe failed: {reason}"),
                                fix_hint: Some(format!("Repair with `diffread setup {}`", spec.id)),
                            });
                        }
                    }
                } else {
                    checks.push(DoctorCheck {
                        name: format!("Agent: {}", spec.display_name),
                        level: CheckLevel::Ok,
                        detail: format!("configured ({})", spec.mode.label()),
                        fix_hint: None,
                    });
                }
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

enum HookProbeResult {
    Ok,
    Skipped,
    Failed(String),
}

fn probe_installed_hook(agent_id: &str) -> HookProbeResult {
    let Some(home) = dirs::home_dir() else {
        return HookProbeResult::Skipped;
    };
    let Some(cmd) = extract_configured_hook_command(agent_id, &home) else {
        return HookProbeResult::Skipped;
    };

    let probe_input = r#"{"conversationId":"doctor-probe","toolName":"noop","toolCall":{"id":"probe","name":"noop","args":{}}}"#;

    let child = if cfg!(windows) {
        Command::new("cmd")
            .args(["/C", &cmd])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
    } else {
        Command::new("sh")
            .args(["-c", &cmd])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
    };

    let mut child = match child {
        Ok(c) => c,
        Err(e) => return HookProbeResult::Failed(format!("could not launch hook command ({e})")),
    };

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(probe_input.as_bytes());
    }

    match child.wait_with_output() {
        Ok(out) if out.status.success() => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            if stdout.trim().is_empty() || serde_json::from_str::<Value>(stdout.trim()).is_ok() {
                HookProbeResult::Ok
            } else {
                HookProbeResult::Failed("hook stdout is not valid JSON".into())
            }
        }
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr);
            HookProbeResult::Failed(format!(
                "exit status {} ({})",
                out.status,
                err.trim().chars().take(100).collect::<String>()
            ))
        }
        Err(e) => HookProbeResult::Failed(format!("failed waiting on hook ({e})")),
    }
}

fn extract_configured_hook_command(agent_id: &str, home: &Path) -> Option<String> {
    match agent_id {
        "antigravity" => {
            let v = read_json(&home.join(".gemini").join("config").join("hooks.json"))?;
            v.get("diffread")?
                .get("PostToolUse")?
                .get(0)?
                .get("hooks")?
                .get(0)?
                .get("command")?
                .as_str()
                .map(String::from)
        }
        "claude-code" => find_diffread_command_in_hooks(
            &read_json(&home.join(".claude").join("settings.json"))?,
            "PreToolUse",
        ),
        "codex" => find_diffread_command_in_hooks(
            &read_json(&home.join(".codex").join("hooks.json"))?,
            "PreToolUse",
        ),
        "factory-droid" => find_diffread_command_in_hooks(
            &read_json(&home.join(".factory").join("settings.json"))?,
            "PreToolUse",
        ),
        "grok-build" => find_diffread_command_in_hooks(
            &read_json(&home.join(".grok").join("hooks").join("diffread.json"))?,
            "PreToolUse",
        ),
        "cursor" => {
            let v = read_json(&home.join(".cursor").join("hooks.json"))?;
            v.get("hooks")?
                .get("beforeReadFile")?
                .as_array()?
                .iter()
                .filter_map(|item| item.get("command").and_then(Value::as_str))
                .find(|s| s.contains("diffread"))
                .map(String::from)
        }
        "github-copilot" => {
            let v = read_json(&home.join(".copilot").join("hooks").join("diffread.json"))?;
            let entry = v.get("hooks")?.get("preToolUse")?.get(0)?;
            let key = if cfg!(windows) { "powershell" } else { "bash" };
            entry.get(key)?.as_str().map(String::from)
        }
        "cline" => {
            let dir = home.join("Documents").join("Cline").join("Hooks");
            if cfg!(windows) {
                let p = dir.join("PreToolUse.ps1");
                p.exists().then(|| {
                    format!(
                        "powershell -NoProfile -ExecutionPolicy Bypass -File \"{}\"",
                        p.display()
                    )
                })
            } else {
                let p = dir.join("PreToolUse");
                p.exists().then(|| format!("\"{}\"", p.display()))
            }
        }
        _ => None,
    }
}

fn read_json(path: &Path) -> Option<Value> {
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn find_diffread_command_in_hooks(root: &Value, event: &str) -> Option<String> {
    let arr = root.get("hooks")?.get(event)?.as_array()?;
    for entry in arr {
        if let Some(sub) = entry.get("hooks").and_then(Value::as_array) {
            for h in sub {
                if let Some(cmd) = h.get("command").and_then(Value::as_str)
                    && cmd.contains("diffread")
                {
                    return Some(cmd.to_string());
                }
            }
        }
    }
    None
}
