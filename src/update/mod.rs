use crate::agents::{AGENTS, uninstall_agent};
use crate::config::Config;
use crate::service;
use std::process::Command;
use std::time::Duration;

const REPO: &str = "liwidale/diffread";

#[derive(Debug, Clone)]
pub enum UpdateCheck {
    UpToDate { current: String },
    UpdateAvailable { current: String, latest: String },
    NoPublishedRelease { current: String },
}

pub async fn check_latest_release() -> Result<UpdateCheck, String> {
    let current = format!("v{}", env!("CARGO_PKG_VERSION"));
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(4))
        .user_agent("diffread-updater")
        .build()
        .map_err(|e| format!("failed to build HTTP client: {e}"))?;

    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("could not reach GitHub Releases: {e}"))?;

    if resp.status().as_u16() == 404 {
        return Ok(UpdateCheck::NoPublishedRelease { current });
    }
    if !resp.status().is_success() {
        return Err(format!("GitHub API returned status {}", resp.status()));
    }

    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("invalid release JSON: {e}"))?;
    let Some(tag) = body.get("tag_name").and_then(serde_json::Value::as_str) else {
        return Ok(UpdateCheck::NoPublishedRelease { current });
    };

    if tag.trim_start_matches('v') == current.trim_start_matches('v') {
        Ok(UpdateCheck::UpToDate { current })
    } else {
        Ok(UpdateCheck::UpdateAvailable {
            current,
            latest: tag.to_string(),
        })
    }
}

pub fn run_self_update() -> Result<(), String> {
    let install_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));

    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("powershell");
        cmd.args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            "irm https://raw.githubusercontent.com/liwidale/diffread/main/install.ps1 | iex",
        ]);
        if let Some(dir) = install_dir {
            cmd.env("DIFFREAD_INSTALL_DIR", dir);
        }
        let status = cmd
            .status()
            .map_err(|e| format!("failed to run PowerShell updater: {e}"))?;
        if !status.success() {
            return Err("installer script exited with a non-zero status".into());
        }
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        let mut cmd = Command::new("bash");
        cmd.args([
            "-c",
            "curl -fsSL https://raw.githubusercontent.com/liwidale/diffread/main/install.sh | bash",
        ]);
        if let Some(dir) = install_dir {
            cmd.env("DIFFREAD_INSTALL_DIR", dir);
        }
        let status = cmd
            .status()
            .map_err(|e| format!("failed to run bash updater: {e}"))?;
        if !status.success() {
            return Err("installer script exited with a non-zero status".into());
        }
        Ok(())
    }
}

pub fn run_self_uninstall(cfg: &Config) -> Result<Vec<String>, String> {
    let mut notes = Vec::new();
    for spec in AGENTS {
        if let Ok(res) = uninstall_agent(spec) {
            notes.push(format!("{}: {}", res.agent_id, res.summary));
        }
    }
    if let Ok(msg) = service::uninstall(cfg) {
        notes.push(format!("service: {msg}"));
    }
    let data_dir = Config::data_dir();
    if data_dir.exists() {
        let _ = std::fs::remove_dir_all(&data_dir);
        notes.push(format!("removed {}", data_dir.display()));
    }

    if let Ok(exe) = std::env::current_exe() {
        #[cfg(target_os = "windows")]
        {
            // Schedule deletion after process exit because Windows locks running executables.
            let exe_str = exe.to_string_lossy().to_string();
            let _ = Command::new("cmd")
                .args([
                    "/C",
                    &format!("ping 127.0.0.1 -n 2 > nul & del /F /Q \"{exe_str}\""),
                ])
                .spawn();
            notes.push(format!("scheduled binary removal ({exe_str})"));
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = std::fs::remove_file(&exe);
            notes.push(format!("removed {}", exe.display()));
        }
    }

    Ok(notes)
}
