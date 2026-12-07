use crate::config::Config;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct ServiceStatus {
    pub installed: bool,
    pub running: bool,
    pub healthy: bool,
    pub endpoint: String,
    pub detail: String,
}

pub fn pid_file_path() -> PathBuf {
    Config::data_dir().join("proxy.pid")
}

pub fn log_file_path() -> PathBuf {
    Config::data_dir().join("proxy.log")
}

pub async fn check_health(cfg: &Config) -> bool {
    let url = format!("{}/_diffread/health", cfg.base_url());
    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_millis(500))
        .build()
    else {
        return false;
    };
    matches!(client.get(url).send().await, Ok(r) if r.status().is_success())
}

pub async fn status(cfg: &Config) -> ServiceStatus {
    let healthy = check_health(cfg).await;
    let installed = is_service_installed();
    let pid = read_pid();
    let running = healthy || pid.is_some_and(is_pid_alive);

    let detail = match (installed, running, healthy) {
        (true, true, true) => format!("installed and serving on {}", cfg.base_url()),
        (false, true, true) => format!(
            "running manually on {} (autostart not installed)",
            cfg.base_url()
        ),
        (true, false, _) => "installed for login autostart, currently stopped".into(),
        (true, true, false) => "process active, health endpoint not responding".into(),
        (false, false, _) => "not installed and not running".into(),
        (false, true, false) => "process active without autostart".into(),
    };

    ServiceStatus {
        installed,
        running,
        healthy,
        endpoint: cfg.base_url(),
        detail,
    }
}

pub async fn install_and_start(cfg: &Config) -> Result<String, String> {
    let data_dir = Config::data_dir();
    std::fs::create_dir_all(&data_dir)
        .map_err(|e| format!("failed to create {}: {e}", data_dir.display()))?;

    let exe = std::env::current_exe()
        .map_err(|e| format!("failed to resolve current binary path: {e}"))?;

    install_platform_autostart(&exe, cfg)?;

    if !check_health(cfg).await {
        start_detached(&exe, cfg).await?;
    }

    Ok(format!(
        "installed background service and verified health at {}/_diffread/health",
        cfg.base_url()
    ))
}

pub async fn start_only(cfg: &Config) -> Result<String, String> {
    if check_health(cfg).await {
        return Ok(format!(
            "DiffRead proxy is already running at {}",
            cfg.base_url()
        ));
    }
    let exe = std::env::current_exe()
        .map_err(|e| format!("failed to resolve current binary path: {e}"))?;
    start_detached(&exe, cfg).await?;
    Ok(format!("started DiffRead proxy at {}", cfg.base_url()))
}

pub fn stop_only() -> Result<String, String> {
    stop_platform_service()?;
    if let Some(pid) = read_pid() {
        kill_pid(pid);
        let _ = std::fs::remove_file(pid_file_path());
    }
    Ok("stopped DiffRead background proxy".into())
}

pub fn uninstall(cfg: &Config) -> Result<String, String> {
    let _ = stop_only();
    uninstall_platform_autostart()?;
    let _ = clear_desktop_gui_env();
    let _ = cfg;
    Ok("removed DiffRead background service and login autostart".into())
}

async fn start_detached(exe: &std::path::Path, cfg: &Config) -> Result<(), String> {
    let data_dir = Config::data_dir();
    std::fs::create_dir_all(&data_dir)
        .map_err(|e| format!("failed to create {}: {e}", data_dir.display()))?;

    #[cfg(target_os = "macos")]
    {
        if is_service_installed() {
            let _ = macos_launchctl_load();
            if wait_for_health(cfg).await {
                return Ok(());
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        if is_service_installed() {
            let _ = Command::new("systemctl")
                .args(["--user", "start", "diffread.service"])
                .status();
            if wait_for_health(cfg).await {
                return Ok(());
            }
        }
    }

    let log_file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_file_path())
        .map_err(|e| format!("failed to open proxy log: {e}"))?;
    let log_err = log_file
        .try_clone()
        .map_err(|e| format!("failed to clone log handle: {e}"))?;

    let mut cmd = Command::new(exe);
    cmd.args([
        "proxy",
        "--bind",
        &cfg.bind,
        "--port",
        &cfg.port.to_string(),
    ])
    .stdin(std::process::Stdio::null())
    .stdout(std::process::Stdio::from(log_file))
    .stderr(std::process::Stdio::from(log_err));

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        cmd.creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS);
    }

    let child = cmd
        .spawn()
        .map_err(|e| format!("failed to spawn background proxy: {e}"))?;
    let _ = std::fs::write(pid_file_path(), child.id().to_string());

    if wait_for_health(cfg).await {
        Ok(())
    } else {
        Err(format!(
            "proxy spawned (pid {}) but did not answer at {}/_diffread/health — inspect {}",
            child.id(),
            cfg.base_url(),
            log_file_path().display()
        ))
    }
}

async fn wait_for_health(cfg: &Config) -> bool {
    for _ in 0..20 {
        if check_health(cfg).await {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(125)).await;
    }
    false
}

fn read_pid() -> Option<u32> {
    std::fs::read_to_string(pid_file_path())
        .ok()?
        .trim()
        .parse::<u32>()
        .ok()
}

#[cfg(target_os = "windows")]
fn is_pid_alive(pid: u32) -> bool {
    let out = Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH"])
        .output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout).contains(&pid.to_string()),
        Err(_) => false,
    }
}

#[cfg(not(target_os = "windows"))]
fn is_pid_alive(pid: u32) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(target_os = "windows")]
fn kill_pid(pid: u32) {
    let _ = Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/F"])
        .status();
}

#[cfg(not(target_os = "windows"))]
fn kill_pid(pid: u32) {
    let _ = Command::new("kill").arg(pid.to_string()).status();
}

#[cfg(target_os = "windows")]
fn windows_vbs_launcher_path() -> PathBuf {
    Config::data_dir().join("start-proxy.vbs")
}

#[cfg(target_os = "windows")]
fn is_service_installed() -> bool {
    let reg_ok = Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            "DiffReadProxy",
        ])
        .output()
        .is_ok_and(|o| o.status.success());
    reg_ok && windows_vbs_launcher_path().exists()
}

#[cfg(target_os = "windows")]
fn install_platform_autostart(exe: &std::path::Path, cfg: &Config) -> Result<(), String> {
    let vbs_path = windows_vbs_launcher_path();
    let exe_escaped = exe.to_string_lossy().replace('"', "\"\"");
    let vbs_body = format!(
        "Set sh = CreateObject(\"WScript.Shell\")\r\n\
         sh.Run \"\"\"{exe_escaped}\"\" proxy --bind {} --port {}\", 0, False\r\n",
        cfg.bind, cfg.port
    );
    std::fs::write(&vbs_path, vbs_body)
        .map_err(|e| format!("failed to write {}: {e}", vbs_path.display()))?;

    let cmd_value = format!("wscript.exe \"{}\"", vbs_path.display());
    let status = Command::new("reg")
        .args([
            "add",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            "DiffReadProxy",
            "/t",
            "REG_SZ",
            "/d",
            &cmd_value,
            "/f",
        ])
        .status()
        .map_err(|e| format!("failed to register Windows login startup: {e}"))?;

    if !status.success() {
        return Err("reg.exe failed while registering DiffReadProxy startup entry".into());
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn stop_platform_service() -> Result<(), String> {
    Ok(())
}

#[cfg(target_os = "windows")]
fn uninstall_platform_autostart() -> Result<(), String> {
    let _ = Command::new("reg")
        .args([
            "delete",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            "DiffReadProxy",
            "/f",
        ])
        .status();
    let vbs = windows_vbs_launcher_path();
    if vbs.exists() {
        let _ = std::fs::remove_file(vbs);
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn macos_plist_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Library")
        .join("LaunchAgents")
        .join("com.liwidale.diffread.plist")
}

#[cfg(target_os = "macos")]
fn is_service_installed() -> bool {
    macos_plist_path().exists()
}

#[cfg(target_os = "macos")]
fn install_platform_autostart(exe: &std::path::Path, cfg: &Config) -> Result<(), String> {
    let plist = macos_plist_path();
    if let Some(parent) = plist.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
    }
    let log_path = log_file_path();
    let content = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n\
         <dict>\n\
           <key>Label</key><string>com.liwidale.diffread</string>\n\
           <key>ProgramArguments</key>\n\
           <array>\n\
             <string>{}</string>\n\
             <string>proxy</string>\n\
             <string>--bind</string><string>{}</string>\n\
             <string>--port</string><string>{}</string>\n\
           </array>\n\
           <key>RunAtLoad</key><true/>\n\
           <key>KeepAlive</key><true/>\n\
           <key>StandardOutPath</key><string>{}</string>\n\
           <key>StandardErrorPath</key><string>{}</string>\n\
         </dict>\n\
         </plist>\n",
        exe.display(),
        cfg.bind,
        cfg.port,
        log_path.display(),
        log_path.display(),
    );
    std::fs::write(&plist, content)
        .map_err(|e| format!("failed to write {}: {e}", plist.display()))?;
    let _ = macos_launchctl_load();
    Ok(())
}

#[cfg(target_os = "macos")]
fn macos_launchctl_load() -> Result<(), String> {
    let plist = macos_plist_path();
    let _ = Command::new("launchctl")
        .args(["unload", &plist.to_string_lossy()])
        .status();
    let _ = Command::new("launchctl")
        .args(["load", "-w", &plist.to_string_lossy()])
        .status();
    Ok(())
}

#[cfg(target_os = "macos")]
fn stop_platform_service() -> Result<(), String> {
    let plist = macos_plist_path();
    if plist.exists() {
        let _ = Command::new("launchctl")
            .args(["unload", &plist.to_string_lossy()])
            .status();
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn uninstall_platform_autostart() -> Result<(), String> {
    let plist = macos_plist_path();
    if plist.exists() {
        let _ = Command::new("launchctl")
            .args(["unload", "-w", &plist.to_string_lossy()])
            .status();
        let _ = std::fs::remove_file(plist);
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn linux_unit_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".config")
        .join("systemd")
        .join("user")
        .join("diffread.service")
}

#[cfg(target_os = "linux")]
fn is_service_installed() -> bool {
    linux_unit_path().exists()
}

#[cfg(target_os = "linux")]
fn install_platform_autostart(exe: &std::path::Path, cfg: &Config) -> Result<(), String> {
    let unit = linux_unit_path();
    if let Some(parent) = unit.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
    }
    let content = format!(
        "[Unit]\n\
         Description=DiffRead local KV-cache-safe diff proxy\n\
         After=network.target\n\n\
         [Service]\n\
         Type=simple\n\
         ExecStart=\"{}\" proxy --bind {} --port {}\n\
         Restart=on-failure\n\
         RestartSec=2\n\n\
         [Install]\n\
         WantedBy=default.target\n",
        exe.display(),
        cfg.bind,
        cfg.port
    );
    std::fs::write(&unit, content)
        .map_err(|e| format!("failed to write {}: {e}", unit.display()))?;
    let _ = Command::new("systemctl")
        .args(["--user", "daemon-reload"])
        .status();
    let _ = Command::new("systemctl")
        .args(["--user", "enable", "--now", "diffread.service"])
        .status();
    Ok(())
}

#[cfg(target_os = "linux")]
fn stop_platform_service() -> Result<(), String> {
    let _ = Command::new("systemctl")
        .args(["--user", "stop", "diffread.service"])
        .status();
    Ok(())
}

#[cfg(target_os = "linux")]
fn uninstall_platform_autostart() -> Result<(), String> {
    let _ = Command::new("systemctl")
        .args(["--user", "disable", "--now", "diffread.service"])
        .status();
    let unit = linux_unit_path();
    if unit.exists() {
        let _ = std::fs::remove_file(unit);
    }
    let _ = Command::new("systemctl")
        .args(["--user", "daemon-reload"])
        .status();
    Ok(())
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
fn is_service_installed() -> bool {
    false
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
fn install_platform_autostart(_exe: &std::path::Path, _cfg: &Config) -> Result<(), String> {
    Err("background service autostart is supported on Windows, macOS and Linux".into())
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
fn stop_platform_service() -> Result<(), String> {
    Ok(())
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
fn uninstall_platform_autostart() -> Result<(), String> {
    Ok(())
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
const MANAGED_GUI_ENV_KEYS: &[&str] = &[
    "ANTHROPIC_BASE_URL",
    "OPENAI_BASE_URL",
    "GOOGLE_GEMINI_BASE_URL",
    "XAI_BASE_URL",
    "DEEPSEEK_BASE_URL",
    "MOONSHOT_BASE_URL",
    "KIMI_BASE_URL",
    "ZAI_BASE_URL",
    "OPENROUTER_BASE_URL",
];

pub fn set_desktop_gui_env(vars: &BTreeMap<String, String>) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        for (key, val) in vars {
            let st = Command::new("reg")
                .args([
                    "add",
                    r"HKCU\Environment",
                    "/v",
                    key,
                    "/t",
                    "REG_SZ",
                    "/d",
                    val,
                    "/f",
                ])
                .status()
                .map_err(|e| format!("failed to set Windows user env {key}: {e}"))?;
            if !st.success() {
                return Err(format!("reg.exe failed setting {key} in HKCU\\Environment"));
            }
        }
        broadcast_windows_env_change();
        Ok(format!(
            "wrote {} user env vars to HKCU\\Environment",
            vars.len()
        ))
    }

    #[cfg(target_os = "macos")]
    {
        let plist = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Library")
            .join("LaunchAgents")
            .join("com.liwidale.diffread.env.plist");
        if let Some(parent) = plist.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut cmds = Vec::new();
        for (k, v) in vars {
            let _ = Command::new("launchctl").args(["setenv", k, v]).status();
            cmds.push(format!("launchctl setenv {k} \"{v}\""));
        }
        let joined = cmds.join("; ");
        let body = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
             <plist version=\"1.0\">\n\
             <dict>\n\
               <key>Label</key><string>com.liwidale.diffread.env</string>\n\
               <key>ProgramArguments</key>\n\
               <array><string>/bin/sh</string><string>-c</string><string>{joined}</string></array>\n\
               <key>RunAtLoad</key><true/>\n\
             </dict>\n\
             </plist>\n"
        );
        std::fs::write(&plist, body).map_err(|e| e.to_string())?;
        Ok(format!("applied {} GUI env vars via launchctl", vars.len()))
    }

    #[cfg(target_os = "linux")]
    {
        let dir = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".config")
            .join("environment.d");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let conf = dir.join("90-diffread.conf");
        let body: String = vars.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
        std::fs::write(&conf, body).map_err(|e| e.to_string())?;
        Ok(format!(
            "wrote {} GUI env vars to {}",
            vars.len(),
            conf.display()
        ))
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        let _ = vars;
        Ok("skipped OS GUI env export on unsupported platform".into())
    }
}

pub fn clear_desktop_gui_env() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        for key in MANAGED_GUI_ENV_KEYS {
            if let Ok(out) = Command::new("reg")
                .args(["query", r"HKCU\Environment", "/v", key])
                .output()
            {
                let text = String::from_utf8_lossy(&out.stdout);
                if text.contains("127.0.0.1") || text.contains("localhost") {
                    let _ = Command::new("reg")
                        .args(["delete", r"HKCU\Environment", "/v", key, "/f"])
                        .status();
                }
            }
        }
        broadcast_windows_env_change();
        Ok("cleared DiffRead user env vars from HKCU\\Environment".into())
    }

    #[cfg(target_os = "macos")]
    {
        for key in MANAGED_GUI_ENV_KEYS {
            let _ = Command::new("launchctl").args(["unsetenv", key]).status();
        }
        let plist = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Library")
            .join("LaunchAgents")
            .join("com.liwidale.diffread.env.plist");
        if plist.exists() {
            let _ = std::fs::remove_file(plist);
        }
        Ok("cleared DiffRead launchctl GUI env vars".into())
    }

    #[cfg(target_os = "linux")]
    {
        let conf = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".config")
            .join("environment.d")
            .join("90-diffread.conf");
        if conf.exists() {
            let _ = std::fs::remove_file(conf);
        }
        Ok("removed ~/.config/environment.d/90-diffread.conf".into())
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        Ok("no GUI env vars to clear".into())
    }
}

#[cfg(target_os = "windows")]
fn broadcast_windows_env_change() {
    // Notify Explorer and newly launched Desktop apps of updated HKCU\Environment.
    let _ = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            "Add-Type -Namespace Win32 -Name Native -MemberDefinition '[DllImport(\"user32.dll\",SetLastError=true,CharSet=CharSet.Auto)]public static extern IntPtr SendMessageTimeout(IntPtr hWnd,uint Msg,UIntPtr wParam,string lParam,uint fuFlags,uint uTimeout,out UIntPtr lpdwResult);'; $res=[UIntPtr]::Zero; [Win32.Native]::SendMessageTimeout([IntPtr]0xffff,0x001A,[UIntPtr]::Zero,'Environment',2,1000,[ref]$res) | Out-Null",
        ])
        .status();
}
