use crate::agents::{
    AGENTS, collect_gui_env_vars, has_desktop_or_ide_surface, install_agent, is_agent_configured,
    is_agent_installed, uninstall_agent,
};
use crate::cli::{run_agents_list, run_bench, run_doctor, run_wrapped, set_remote_pause};
use crate::config::{Config, Preset};
use crate::doctor;
use crate::service;
use crate::telemetry::DashboardSnapshot;
use crate::update::{self, UpdateCheck};
use console::{Style, Term, style};
use dialoguer::theme::ColorfulTheme;
use dialoguer::{Confirm, Input, MultiSelect, Select};
use std::process::Command;
use std::time::Duration;

const REPO_URL: &str = "https://github.com/liwidale/diffread";
// Closest xterm-256 palette index (#afffff) to the #9df0f5 brand accent.
const ACCENT_COLOR_256: u8 = 159;

const ASCII_LOGO: &[&str] = &[
    "  ▄▄▄▄▄▄       ▄▄  ▄▄ ▄▄▄▄▄▄                     ",
    " █▀██▀▀██     ██  ██ █▀██▀▀▀█▄                 █▄",
    "   ██   ██ ▀▀▄██▄▄██▄  ██▄▄▄█▀                 ██",
    "   ██   ██ ██ ██  ██   ██▀▀█▄   ▄█▀█▄ ▄▀▀█▄ ▄████",
    " ▄ ██   ██ ██ ██  ██ ▄ ██  ██   ██▄█▀ ▄█▀██ ██ ██",
    " ▀██▀███▀ ▄██▄██ ▄██ ▀██▀  ▀██▀▄▀█▄▄▄▄▀█▄██▄█▀███",
    "              ██  ██                             ",
    "             ▀▀  ▀▀                              ",
];

pub(crate) fn diffread_theme() -> ColorfulTheme {
    ColorfulTheme {
        defaults_style: Style::new().for_stderr().dim(),
        prompt_style: Style::new().for_stderr().white(),
        prompt_prefix: style(">".to_string())
            .for_stderr()
            .color256(ACCENT_COLOR_256),
        prompt_suffix: style("·".to_string()).for_stderr().dim(),
        success_prefix: style("·".to_string())
            .for_stderr()
            .color256(ACCENT_COLOR_256),
        success_suffix: style("·".to_string()).for_stderr().dim(),
        error_prefix: style("x".to_string()).for_stderr().red(),
        error_style: Style::new().for_stderr().red(),
        hint_style: Style::new().for_stderr().dim(),
        values_style: Style::new().for_stderr().color256(ACCENT_COLOR_256),
        active_item_style: Style::new().for_stderr().color256(ACCENT_COLOR_256).bold(),
        inactive_item_style: Style::new().for_stderr().dim(),
        active_item_prefix: style(">".to_string())
            .for_stderr()
            .color256(ACCENT_COLOR_256)
            .bold(),
        inactive_item_prefix: style(" ".to_string()).for_stderr(),
        checked_item_prefix: style("[x]".to_string())
            .for_stderr()
            .color256(ACCENT_COLOR_256),
        unchecked_item_prefix: style("[ ]".to_string()).for_stderr().dim(),
        picked_item_prefix: style(">".to_string())
            .for_stderr()
            .color256(ACCENT_COLOR_256)
            .bold(),
        unpicked_item_prefix: style(" ".to_string()).for_stderr(),
    }
}

fn print_ascii_banner() {
    for line in ASCII_LOGO {
        let chars: Vec<char> = line.chars().collect();
        let split = 21.min(chars.len());
        let left: String = chars[..split].iter().collect();
        let right: String = chars[split..].iter().collect();
        println!(
            "{}{}",
            style(left).white().bold(),
            style(right).color256(ACCENT_COLOR_256)
        );
    }
    println!(
        "  {}  {}",
        style(format!("v{}", env!("CARGO_PKG_VERSION"))).dim(),
        style(REPO_URL).dim()
    );
    println!();
}

pub async fn run_interactive_hub(mut cfg: Config) -> Result<i32, String> {
    let term = Term::stdout();
    let theme = diffread_theme();

    if cfg.auto_update {
        tokio::spawn(async {
            if let Ok(UpdateCheck::UpdateAvailable { .. }) = update::check_latest_release().await {
                let _ = update::run_self_update();
            }
        });
    }

    if Config::is_first_run() {
        run_first_time_wizard(&cfg, &theme, &term).await?;
    }

    loop {
        let _ = term.clear_screen();
        let snap = print_status_header(&cfg).await;
        let is_paused = snap.as_ref().is_some_and(|s| s.paused);

        let pause_label = if is_paused {
            "Resume deduplication (currently paused)"
        } else {
            "Pause deduplication (temporary passthrough)"
        };

        let actions = [
            "Quick setup (configure detected agents automatically)",
            "Configure specific agents (CLI, IDE and Desktop)",
            pause_label,
            "Check setup (Doctor)",
            "Open live web dashboard",
            "Launch an agent session behind DiffRead",
            "Settings (presets and advanced)",
            "Background service (autostart, start, stop)",
            "Run token savings demo (6-read benchmark)",
            "Update or uninstall DiffRead",
            "Exit",
        ];

        let selection = Select::with_theme(&theme)
            .with_prompt("Use arrow keys to choose, Enter to confirm")
            .items(&actions)
            .default(0)
            .interact_opt()
            .map_err(|e| format!("interactive menu error: {e}"))?;

        let Some(choice) = selection else {
            return Ok(0);
        };

        println!();
        match choice {
            0 => run_quick_setup(&cfg, &theme, &term).await?,
            1 => handle_configure_agents(&cfg, &theme, false).await?,
            2 => {
                match set_remote_pause(&cfg, !is_paused).await {
                    Ok(msg) => println!("{msg}"),
                    Err(e) => eprintln!("error: {e}"),
                }
                pause_for_enter(&term);
            }
            3 => handle_doctor(&cfg, &theme, &term).await?,
            4 => handle_open_inspector(&cfg).await?,
            5 => {
                if let Some(cmd) = pick_agent_to_launch(&theme)? {
                    let _ = run_wrapped(cfg.clone(), false, 0, cmd).await;
                    pause_for_enter(&term);
                }
            }
            6 => handle_settings(&mut cfg, &theme)?,
            7 => handle_service_menu(&cfg, &theme).await?,
            8 => {
                let _ = run_bench(&cfg, None, 6, false);
                pause_for_enter(&term);
            }
            9 => {
                if handle_update_or_uninstall(&mut cfg, &theme, &term).await? {
                    return Ok(0);
                }
            }
            _ => return Ok(0),
        }
    }
}

async fn run_first_time_wizard(
    cfg: &Config,
    theme: &ColorfulTheme,
    term: &Term,
) -> Result<(), String> {
    let _ = term.clear_screen();
    print_ascii_banner();
    println!("{}", style("-".repeat(64)).dim());
    println!("DiffRead trims repeated file reads into small unified diffs without");
    println!("breaking your AI provider's prompt cache.");
    println!();
    println!("  - Local proxy on {}", cfg.base_url());
    println!("  - Backs up existing agent configs before making any change");
    println!("  - Can be paused in one click or fully undone anytime");
    println!();

    let detected: Vec<_> = AGENTS.iter().filter(|a| is_agent_installed(a)).collect();
    if detected.is_empty() {
        println!("No supported coding agents were auto-detected yet.");
        println!("You can configure any of the 16 agents from the main menu.");
        Config::mark_onboarded();
        pause_for_enter(term);
        return Ok(());
    }

    let names: Vec<&str> = detected.iter().map(|a| a.display_name).collect();
    println!(
        "Detected on this computer: {}",
        style(names.join(", ")).green()
    );
    println!();

    let proceed = Confirm::with_theme(theme)
        .with_prompt("Enable DiffRead and start the background service for these agents now")
        .default(true)
        .interact()
        .unwrap_or(false);

    Config::mark_onboarded();
    if proceed {
        apply_quick_setup(cfg, &detected).await?;
        println!(
            "\nReady. Use your agents normally and open {}/_diffread anytime to view savings.",
            cfg.base_url()
        );
        pause_for_enter(term);
    }
    Ok(())
}

async fn run_quick_setup(cfg: &Config, theme: &ColorfulTheme, term: &Term) -> Result<(), String> {
    let detected: Vec<_> = AGENTS.iter().filter(|a| is_agent_installed(a)).collect();
    if detected.is_empty() {
        println!("No installed agents detected automatically. Opening full agent selector...\n");
        return handle_configure_agents(cfg, theme, false).await;
    }

    let names: Vec<&str> = detected.iter().map(|a| a.display_name).collect();
    println!("Detected agents: {}", names.join(", "));
    let ok = Confirm::with_theme(theme)
        .with_prompt("Configure these agents, export Desktop env vars and start background service")
        .default(true)
        .interact()
        .unwrap_or(false);
    if !ok {
        return Ok(());
    }

    apply_quick_setup(cfg, &detected).await?;
    pause_for_enter(term);
    Ok(())
}

async fn apply_quick_setup(
    cfg: &Config,
    detected: &[&crate::agents::AgentSpec],
) -> Result<(), String> {
    for spec in detected {
        let res = install_agent(spec, cfg)?;
        println!("  [OK] {:<15} {}", res.agent_id, res.summary);
    }
    if detected.iter().any(|s| has_desktop_or_ide_surface(s)) {
        let vars = collect_gui_env_vars(detected, cfg);
        match service::set_desktop_gui_env(&vars) {
            Ok(msg) => println!("  [OK] {:<15} {msg}", "desktop-env"),
            Err(e) => eprintln!("error: {e}"),
        }
    }
    match service::install_and_start(cfg).await {
        Ok(msg) => println!("  [OK] {:<15} {msg}", "service"),
        Err(e) => eprintln!("error: {e}"),
    }
    Config::mark_onboarded();
    Ok(())
}

async fn print_status_header(cfg: &Config) -> Option<DashboardSnapshot> {
    let st = service::status(cfg).await;
    let detected = AGENTS.iter().filter(|a| is_agent_installed(a)).count();
    let configured = AGENTS
        .iter()
        .filter(|a| is_agent_installed(a) && is_agent_configured(a))
        .count();
    let snap = if st.healthy {
        fetch_live_snapshot(cfg).await
    } else {
        None
    };

    print_ascii_banner();
    println!("{}", style("-".repeat(66)).dim());

    let proxy_line = if st.healthy {
        let mode_tag = if snap.as_ref().is_some_and(|s| s.paused) {
            style("paused").yellow()
        } else {
            style("active").green()
        };
        format!(
            "{mode_tag} at {} ({})",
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
        "  Agents:  {} configured / {} detected ({} supported)",
        configured,
        detected,
        AGENTS.len()
    );
    println!(
        "  Preset:  {} · Auto-update: {}",
        cfg.active_preset_name(),
        if cfg.auto_update { "on" } else { "off" }
    );

    if let Some(ref s) = snap {
        println!(
            "  Savings: {} tok ({:.1}%) · {} diffs · {} stubs · {} KV breaks",
            s.total_saved_tokens,
            s.savings_percent,
            s.diffs_served,
            s.stubs_served,
            s.kv_prefix_breaks
        );
    }
    println!("{}\n", style("-".repeat(66)).dim());
    snap
}

async fn handle_doctor(cfg: &Config, theme: &ColorfulTheme, term: &Term) -> Result<(), String> {
    let report = doctor::run_diagnostics(cfg).await;
    let _ = run_doctor(cfg, false, false).await;

    if !report.healthy && (!report.unconfigured_agent_ids.is_empty() || report.needs_service) {
        println!();
        let fix = Confirm::with_theme(theme)
            .with_prompt("Fix detected issues automatically now")
            .default(true)
            .interact()
            .unwrap_or(false);
        if fix {
            let results = doctor::auto_fix(cfg, &report).await;
            println!();
            for line in results {
                println!("  [FIX] {line}");
            }
        }
    }
    pause_for_enter(term);
    Ok(())
}

async fn handle_configure_agents(
    cfg: &Config,
    theme: &ColorfulTheme,
    uninstall: bool,
) -> Result<(), String> {
    let items: Vec<String> = AGENTS
        .iter()
        .map(|a| {
            let status = if is_agent_installed(a) && is_agent_configured(a) {
                "active"
            } else if is_agent_installed(a) {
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
        "View all 16 supported agents",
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
        Some(4) => {
            let _ = run_agents_list(cfg, false);
            pause_for_enter(&Term::stdout());
            None
        }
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
        println!("Starting background proxy so the live dashboard can open...");
        service::start_only(cfg).await?;
    }
    let url = format!("{}/_diffread", cfg.base_url());
    open_url_in_browser(&url);
    println!("Opened {url}");
    pause_for_enter(&Term::stdout());
    Ok(())
}

fn handle_settings(cfg: &mut Config, theme: &ColorfulTheme) -> Result<(), String> {
    let auto_label = format!(
        "Auto-update [{}] (check GitHub Releases on launch)",
        if cfg.auto_update { "on" } else { "off" }
    );
    let ignore_label = format!("Ignored files (ignore_globs) [{}]", cfg.ignore_globs.len());
    let items = [
        "Balanced preset (recommended — 35+ lines, up to 38% diff)",
        "Safe preset (strictest accuracy — 60+ lines, up to 25% diff)",
        "Max savings preset (aggressive — 20+ lines, up to 55% diff)",
        auto_label.as_str(),
        ignore_label.as_str(),
        "Advanced settings (port, manual thresholds, dry-run)",
        "Back",
    ];

    let default_idx = match cfg.active_preset_name() {
        "Balanced" => 0,
        "Safe" => 1,
        "Max savings" => 2,
        _ => 5,
    };

    let pick = Select::with_theme(theme)
        .with_prompt(format!("Current preset: {}", cfg.active_preset_name()))
        .items(&items)
        .default(default_idx)
        .interact_opt()
        .map_err(|e| format!("settings menu error: {e}"))?;

    match pick {
        Some(0) => {
            cfg.apply_preset(Preset::Balanced);
            let path = cfg.save()?;
            println!("Applied Balanced preset and saved to {}", path.display());
            pause_for_enter(&Term::stdout());
            Ok(())
        }
        Some(1) => {
            cfg.apply_preset(Preset::Safe);
            let path = cfg.save()?;
            println!("Applied Safe preset and saved to {}", path.display());
            pause_for_enter(&Term::stdout());
            Ok(())
        }
        Some(2) => {
            cfg.apply_preset(Preset::MaxSavings);
            let path = cfg.save()?;
            println!("Applied Max savings preset and saved to {}", path.display());
            pause_for_enter(&Term::stdout());
            Ok(())
        }
        Some(3) => {
            cfg.auto_update = !cfg.auto_update;
            let path = cfg.save()?;
            println!(
                "Auto-update is now {} (saved to {}).",
                if cfg.auto_update { "on" } else { "off" },
                path.display()
            );
            pause_for_enter(&Term::stdout());
            Ok(())
        }
        Some(4) => handle_ignore_globs(cfg, theme),
        Some(5) => handle_advanced_settings(cfg, theme),
        _ => Ok(()),
    }
}

fn handle_ignore_globs(cfg: &mut Config, theme: &ColorfulTheme) -> Result<(), String> {
    loop {
        if cfg.ignore_globs.is_empty() {
            println!("No ignore patterns configured. All eligible files are deduplicated.\n");
        } else {
            println!("Current ignore_globs patterns:");
            for g in &cfg.ignore_globs {
                println!("  - {g}");
            }
            println!();
        }

        let mut items = vec!["Add ignore glob pattern".to_string()];
        if !cfg.ignore_globs.is_empty() {
            items.push("Remove an existing pattern".to_string());
            items.push("Clear all patterns".to_string());
        }
        items.push("Back".to_string());

        let pick = Select::with_theme(theme)
            .with_prompt("Ignored files (always passed in full)")
            .items(&items)
            .default(0)
            .interact_opt()
            .map_err(|e| format!("ignore_globs menu error: {e}"))?;

        match pick {
            Some(0) => {
                let raw: String = Input::with_theme(theme)
                    .with_prompt("Glob pattern (e.g. AGENTS.md, *.lock, **/generated/**)")
                    .allow_empty(true)
                    .interact_text()
                    .map_err(|e| e.to_string())?;
                let trimmed = raw.trim().to_string();
                if !trimmed.is_empty() && !cfg.ignore_globs.contains(&trimmed) {
                    cfg.ignore_globs.push(trimmed);
                    let path = cfg.save()?;
                    println!("Saved ignore_globs to {}\n", path.display());
                }
            }
            Some(1) if !cfg.ignore_globs.is_empty() => {
                let mut remove_items = cfg.ignore_globs.clone();
                remove_items.push("Cancel".into());
                let idx = Select::with_theme(theme)
                    .with_prompt("Select pattern to remove")
                    .items(&remove_items)
                    .default(0)
                    .interact_opt()
                    .map_err(|e| e.to_string())?;
                if let Some(i) = idx
                    && i < cfg.ignore_globs.len()
                {
                    let removed = cfg.ignore_globs.remove(i);
                    let path = cfg.save()?;
                    println!("Removed `{removed}` (saved to {})\n", path.display());
                }
            }
            Some(2) if !cfg.ignore_globs.is_empty() => {
                cfg.ignore_globs.clear();
                let path = cfg.save()?;
                println!("Cleared ignore_globs (saved to {})\n", path.display());
            }
            _ => return Ok(()),
        }
    }
}

fn handle_advanced_settings(cfg: &mut Config, theme: &ColorfulTheme) -> Result<(), String> {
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
            .with_prompt("Advanced DiffRead settings")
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

async fn handle_update_or_uninstall(
    cfg: &mut Config,
    theme: &ColorfulTheme,
    term: &Term,
) -> Result<bool, String> {
    let toggle_label = if cfg.auto_update {
        "Disable auto-update (currently on)"
    } else {
        "Enable auto-update (currently off)"
    };
    let items = [
        "Check for updates now",
        toggle_label,
        "Remove agent integrations only (keep DiffRead installed)",
        "Completely uninstall DiffRead from this computer",
        "Back",
    ];

    let pick = Select::with_theme(theme)
        .with_prompt("Maintenance")
        .items(&items)
        .default(0)
        .interact_opt()
        .map_err(|e| format!("menu error: {e}"))?;

    match pick {
        Some(0) => {
            match update::check_latest_release().await {
                Ok(UpdateCheck::UpToDate { current }) => {
                    println!("DiffRead {current} is already up to date.");
                }
                Ok(UpdateCheck::NoPublishedRelease { current }) => {
                    println!("Running {current}. No newer GitHub release is published yet.");
                }
                Ok(UpdateCheck::UpdateAvailable { current, latest }) => {
                    println!("Update available: {current} -> {latest}");
                    let apply = Confirm::with_theme(theme)
                        .with_prompt("Download and install the latest version now")
                        .default(true)
                        .interact()
                        .unwrap_or(false);
                    if apply {
                        let was_running = service::status(cfg).await.running;
                        update::run_self_update()?;
                        if was_running {
                            let _ = service::stop_only();
                            let _ = service::start_only(cfg).await;
                        }
                        println!(
                            "\nUpdated to {latest}. Run diffread again to use the new version."
                        );
                        return Ok(true);
                    }
                }
                Err(e) => eprintln!("error: {e}"),
            }
            pause_for_enter(term);
            Ok(false)
        }
        Some(1) => {
            cfg.auto_update = !cfg.auto_update;
            let path = cfg.save()?;
            println!(
                "Auto-update is now {} (saved to {}).",
                if cfg.auto_update { "on" } else { "off" },
                path.display()
            );
            pause_for_enter(term);
            Ok(false)
        }
        Some(2) => {
            handle_configure_agents(cfg, theme, true).await?;
            Ok(false)
        }
        Some(3) => {
            let confirm = Confirm::with_theme(theme)
                .with_prompt(
                    "Revert all agent configs, stop the service and remove DiffRead completely",
                )
                .default(false)
                .interact()
                .unwrap_or(false);
            if confirm {
                let notes = update::run_self_uninstall(cfg)?;
                for n in notes {
                    println!("  {n}");
                }
                println!("\nDiffRead has been removed.");
                return Ok(true);
            }
            Ok(false)
        }
        _ => Ok(false),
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
