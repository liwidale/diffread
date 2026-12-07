use crate::agents::{
    AGENTS, collect_gui_env_vars, has_desktop_or_ide_surface, install_agent, is_agent_installed,
    uninstall_agent,
};
use crate::cli::{run_agents_list, run_bench, run_wrapped};
use crate::config::Config;
use crate::service;
use crate::telemetry::DashboardSnapshot;
use console::{Term, style};
use dialoguer::theme::ColorfulTheme;
use dialoguer::{Confirm, Input, MultiSelect, Select};
use std::process::Command;
use std::time::Duration;

pub async fn run_interactive_hub(mut cfg: Config) -> Result<i32, String> {
    let term = Term::stdout();
    let theme = ColorfulTheme::default();

    loop {
        let _ = term.clear_screen();
        print_status_header(&cfg).await;

        let actions = [
            "Configure agents (CLI, IDE and Desktop)",
            "Launch an agent session with DiffRead",
            "Background service (autostart, start, stop)",
            "Open live web inspector",
            "Settings (port, thresholds, guardrails)",
            "Run A/B token benchmark",
            "View detected agents and live stats",
            "Remove agent integrations",
            "Exit",
        ];

        let selection = Select::with_theme(&theme)
            .with_prompt("Select an action")
            .items(&actions)
            .default(0)
            .interact_opt()
            .map_err(|e| format!("interactive menu error: {e}"))?;

        let Some(choice) = selection else {
            return Ok(0);
        };

        println!();
        match choice {
            0 => handle_configure_agents(&cfg, &theme, false).await?,
            1 => {
                if let Some(cmd) = pick_agent_to_launch(&theme)? {
                    let _ = run_wrapped(cfg.clone(), false, 0, cmd).await;
                    pause_for_enter(&term);
                }
            }
            2 => handle_service_menu(&cfg, &theme).await?,
            3 => handle_open_inspector(&cfg).await?,
            4 => handle_settings(&mut cfg, &theme)?,
            5 => {
                let _ = run_bench(&cfg, None, 6, false);
                pause_for_enter(&term);
            }
            6 => {
                let _ = run_agents_list(&cfg, false);
                println!();
                if let Some(snap) = fetch_live_snapshot(&cfg).await {
                    print_live_stats(&snap);
                } else {
                    println!(
                        "Proxy is currently stopped. Start it from the Background service menu."
                    );
                }
                pause_for_enter(&term);
            }
            7 => handle_configure_agents(&cfg, &theme, true).await?,
            _ => return Ok(0),
        }
    }
}

async fn print_status_header(cfg: &Config) {
    let st = service::status(cfg).await;
    let detected = AGENTS.iter().filter(|a| is_agent_installed(a)).count();
    let snap = if st.healthy {
        fetch_live_snapshot(cfg).await
    } else {
        None
    };

    println!(
        "{} {}",
        style("DiffRead").bold(),
        style(format!("v{}", env!("CARGO_PKG_VERSION"))).dim()
    );
    println!("{}", style("-".repeat(64)).dim());

    let proxy_line = if st.healthy {
        format!(
            "{} at {} ({})",
            style("running").green(),
            st.endpoint,
            if st.installed {
                "autostart on"
            } else {
                "manual"
            }
        )
    } else if st.installed {
        format!("{} (autostart installed)", style("stopped").yellow())
    } else {
        format!("{}", style("stopped").dim())
    };
    println!("  Proxy:   {proxy_line}");
    println!(
        "  Agents:  {} detected / {} supported",
        detected,
        AGENTS.len()
    );

    if let Some(s) = snap {
        println!(
            "  Savings: {} tok ({:.1}%) · {} diffs · {} stubs · {} KV breaks",
            s.total_saved_tokens,
            s.savings_percent,
            s.diffs_served,
            s.stubs_served,
            s.kv_prefix_breaks
        );
    } else {
        println!(
            "  Config:  {} (min {} lines, max diff {:.0}%)",
            Config::config_path().display(),
            cfg.min_lines,
            cfg.max_diff_ratio * 100.0
        );
    }
    println!("{}\n", style("-".repeat(64)).dim());
}

async fn handle_configure_agents(
    cfg: &Config,
    theme: &ColorfulTheme,
    uninstall: bool,
) -> Result<(), String> {
    let items: Vec<String> = AGENTS
        .iter()
        .map(|a| {
            let status = if is_agent_installed(a) {
                "detected"
            } else {
                "available"
            };
            format!(
                "{:<16} {:<20} {:<18} [{}]",
                a.display_name,
                a.surfaces,
                a.mode.label(),
                status
            )
        })
        .collect();
    let defaults: Vec<bool> = AGENTS
        .iter()
        .map(|a| !uninstall && is_agent_installed(a))
        .collect();

    let prompt = if uninstall {
        "Space to toggle, Enter to remove integration"
    } else {
        "Space to toggle, Enter to configure"
    };

    let picks = MultiSelect::with_theme(theme)
        .with_prompt(prompt)
        .items(&items)
        .defaults(&defaults)
        .interact_opt()
        .map_err(|e| format!("selection failed: {e}"))?;

    let Some(indices) = picks else {
        return Ok(());
    };
    if indices.is_empty() {
        return Ok(());
    }

    let selected: Vec<_> = indices.into_iter().map(|i| &AGENTS[i]).collect();
    let has_desktop = selected.iter().any(|s| has_desktop_or_ide_surface(s));

    for spec in &selected {
        let res = if uninstall {
            uninstall_agent(spec)?
        } else {
            install_agent(spec, cfg)?
        };
        let path_note = res
            .path
            .map(|p| format!(" ({})", p.display()))
            .unwrap_or_default();
        println!("  {:<15} {}{}", res.agent_id, res.summary, path_note);
    }

    if !uninstall && has_desktop {
        let export_env = Confirm::with_theme(theme)
            .with_prompt("Export user-level OS GUI environment variables for Desktop apps")
            .default(true)
            .interact()
            .unwrap_or(false);
        if export_env {
            let vars = collect_gui_env_vars(&selected, cfg);
            match service::set_desktop_gui_env(&vars) {
                Ok(msg) => println!("  {:<15} {msg}", "desktop-env"),
                Err(e) => eprintln!("error: {e}"),
            }
        }

        if !service::check_health(cfg).await {
            let start_svc = Confirm::with_theme(theme)
                .with_prompt(
                    "Install and start the background service now so Desktop apps can connect",
                )
                .default(true)
                .interact()
                .unwrap_or(false);
            if start_svc {
                match service::install_and_start(cfg).await {
                    Ok(msg) => println!("  {:<15} {msg}", "service"),
                    Err(e) => eprintln!("error: {e}"),
                }
            }
        }
    } else if uninstall {
        let clear_env = Confirm::with_theme(theme)
            .with_prompt("Also clear user-level OS GUI environment variables")
            .default(false)
            .interact()
            .unwrap_or(false);
        if clear_env {
            match service::clear_desktop_gui_env() {
                Ok(msg) => println!("  {:<15} {msg}", "desktop-env"),
                Err(e) => eprintln!("error: {e}"),
            }
        }
    }

    pause_for_enter(&Term::stdout());
    Ok(())
}

fn pick_agent_to_launch(theme: &ColorfulTheme) -> Result<Option<Vec<String>>, String> {
    let mut entries: Vec<(String, Option<String>)> = AGENTS
        .iter()
        .filter(|a| is_agent_installed(a))
        .filter_map(|a| {
            a.binaries.first().map(|bin| {
                (
                    format!("{} ({bin})", a.display_name),
                    Some((*bin).to_string()),
                )
            })
        })
        .collect();

    entries.push(("Custom command...".into(), None));
    entries.push(("Back".into(), Some(String::new())));

    let labels: Vec<&str> = entries.iter().map(|(l, _)| l.as_str()).collect();
    let pick = Select::with_theme(theme)
        .with_prompt("Choose an agent to run behind DiffRead")
        .items(&labels)
        .default(0)
        .interact_opt()
        .map_err(|e| format!("selection failed: {e}"))?;

    let Some(idx) = pick else {
        return Ok(None);
    };

    match &entries[idx].1 {
        Some(bin) if bin.is_empty() => Ok(None),
        Some(bin) => Ok(Some(vec![bin.clone()])),
        None => {
            let raw: String = Input::with_theme(theme)
                .with_prompt("Command to run (e.g. claude or codex)")
                .interact_text()
                .map_err(|e| format!("input error: {e}"))?;
            let parts: Vec<String> = raw.split_whitespace().map(String::from).collect();
            if parts.is_empty() {
                Ok(None)
            } else {
                Ok(Some(parts))
            }
        }
    }
}

async fn handle_service_menu(cfg: &Config, theme: &ColorfulTheme) -> Result<(), String> {
    let st = service::status(cfg).await;
    println!("Current service state: {}\n", st.detail);

    let items = [
        "Install login autostart and start now",
        "Start proxy in background (without autostart)",
        "Stop background proxy",
        "Uninstall login autostart and stop proxy",
        "Back",
    ];

    let pick = Select::with_theme(theme)
        .with_prompt("Background service action")
        .items(&items)
        .default(if st.healthy { 2 } else { 0 })
        .interact_opt()
        .map_err(|e| format!("selection failed: {e}"))?;

    let msg = match pick {
        Some(0) => Some(service::install_and_start(cfg).await?),
        Some(1) => Some(service::start_only(cfg).await?),
        Some(2) => Some(service::stop_only()?),
        Some(3) => Some(service::uninstall(cfg)?),
        _ => None,
    };

    if let Some(m) = msg {
        println!("\n{m}");
        pause_for_enter(&Term::stdout());
    }
    Ok(())
}

async fn handle_open_inspector(cfg: &Config) -> Result<(), String> {
    if !service::check_health(cfg).await {
        println!("Starting background proxy so the live inspector can serve data...");
        service::start_only(cfg).await?;
    }
    let url = format!("{}/_diffread", cfg.base_url());
    open_url_in_browser(&url);
    println!("Opened {url}");
    pause_for_enter(&Term::stdout());
    Ok(())
}

fn handle_settings(cfg: &mut Config, theme: &ColorfulTheme) -> Result<(), String> {
    loop {
        let items = [
            format!("Proxy port               [{}]", cfg.port),
            format!("Min file lines           [{}]", cfg.min_lines),
            format!(
                "Max diff ratio           [{:.0}%]",
                cfg.max_diff_ratio * 100.0
            ),
            format!("Diff context lines       [{}]", cfg.context_lines),
            format!("Loop breaker turns       [{}]", cfg.loop_breaker_turns),
            format!(
                "Dry-run mode             [{}]",
                if cfg.dry_run { "on" } else { "off" }
            ),
            "Save and return".into(),
            "Discard and return".into(),
        ];

        let pick = Select::with_theme(theme)
            .with_prompt("Edit DiffRead settings")
            .items(&items)
            .default(6)
            .interact_opt()
            .map_err(|e| format!("settings menu error: {e}"))?;

        match pick {
            Some(0) => {
                let p: u16 = Input::with_theme(theme)
                    .with_prompt("Local proxy port")
                    .default(cfg.port)
                    .interact_text()
                    .map_err(|e| e.to_string())?;
                cfg.port = p;
            }
            Some(1) => {
                let n: usize = Input::with_theme(theme)
                    .with_prompt("Minimum file lines before deduplication")
                    .default(cfg.min_lines)
                    .interact_text()
                    .map_err(|e| e.to_string())?;
                cfg.min_lines = n;
            }
            Some(2) => {
                let pct: usize = Input::with_theme(theme)
                    .with_prompt("Max diff size percentage of full file (10-90)")
                    .default((cfg.max_diff_ratio * 100.0).round() as usize)
                    .interact_text()
                    .map_err(|e| e.to_string())?;
                cfg.max_diff_ratio = (pct.clamp(10, 90) as f64) / 100.0;
            }
            Some(3) => {
                let c: usize = Input::with_theme(theme)
                    .with_prompt("Unified diff context lines")
                    .default(cfg.context_lines)
                    .interact_text()
                    .map_err(|e| e.to_string())?;
                cfg.context_lines = c.clamp(1, 10);
            }
            Some(4) => {
                let l: usize = Input::with_theme(theme)
                    .with_prompt("Loop breaker window (turns)")
                    .default(cfg.loop_breaker_turns)
                    .interact_text()
                    .map_err(|e| e.to_string())?;
                cfg.loop_breaker_turns = l;
            }
            Some(5) => {
                cfg.dry_run = !cfg.dry_run;
            }
            Some(6) => {
                let path = cfg.save()?;
                println!("Saved settings to {}", path.display());
                pause_for_enter(&Term::stdout());
                return Ok(());
            }
            _ => {
                *cfg = Config::load();
                return Ok(());
            }
        }
    }
}

async fn fetch_live_snapshot(cfg: &Config) -> Option<DashboardSnapshot> {
    let url = format!("{}/_diffread/api/state", cfg.base_url());
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(500))
        .build()
        .ok()?;
    client.get(url).send().await.ok()?.json().await.ok()
}

fn print_live_stats(snap: &DashboardSnapshot) {
    println!("Live proxy telemetry");
    println!(
        "  Reads:   {} total ({} deduped: {} diffs, {} stubs)",
        snap.total_reads, snap.total_deduped, snap.diffs_served, snap.stubs_served
    );
    println!(
        "  Tokens:  {} raw -> {} sent (saved {} tok, {:.1}%)",
        snap.total_raw_tokens,
        snap.total_sent_tokens,
        snap.total_saved_tokens,
        snap.savings_percent
    );
    println!(
        "  KV:      {:.1}% hit · {} verified turns · {} breaks · {} compaction resets",
        snap.kv_cache_hit_percent,
        snap.kv_verified_turns,
        snap.kv_prefix_breaks,
        snap.compaction_resets
    );
}

fn open_url_in_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("cmd").args(["/C", "start", "", url]).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(url).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
}

fn pause_for_enter(term: &Term) {
    println!("\n{}", style("Press Enter to return to menu...").dim());
    let _ = term.read_line();
}
