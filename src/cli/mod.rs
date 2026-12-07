pub mod interactive;

use crate::agents::{
    AGENTS, collect_gui_env_vars, env_vars_for_run, find_agent, has_desktop_or_ide_surface,
    install_agent, is_agent_installed, uninstall_agent,
};
use crate::config::Config;
use crate::doctor::{self, CheckLevel};
use crate::hooks::run_hook;
use crate::ledger::SessionLedger;
use crate::proxy::{ProxyState, bind_listener, serve};
use crate::replay::{replay_trace_file, run_benchmark};
use crate::service;
use crate::update::{self, UpdateCheck};
use clap::{Parser, Subcommand, ValueEnum};
use console::{Term, style};
use dialoguer::{Confirm, MultiSelect};
use std::io::IsTerminal;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

#[derive(Parser, Debug)]
#[command(
    name = "diffread",
    version,
    about = "KV-cache-safe diff deduplicator for local file reads across coding agents."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,

    /// Shorthand: run an agent command directly after `--` (e.g. `diffread -- claude`).
    #[arg(last = true)]
    pub trailing: Vec<String>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Start an ephemeral local proxy and launch an agent with routed environment variables.
    Run {
        #[arg(long)]
        dry_run: bool,
        #[arg(long, default_value_t = 0)]
        port: u16,
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        cmd: Vec<String>,
    },
    /// Run the persistent multi-agent local proxy and live web inspector.
    Proxy {
        #[arg(long)]
        bind: Option<String>,
        #[arg(long)]
        port: Option<u16>,
        #[arg(long)]
        dry_run: bool,
    },
    /// Configure proxy or hook integration for supported coding agents.
    Setup {
        /// Specific agent id or command name (omit for interactive selector).
        agent: Option<String>,
        #[arg(long)]
        all: bool,
        #[arg(long)]
        uninstall: bool,
        #[arg(long)]
        non_interactive: bool,
        /// Also export user-level OS GUI environment variables for Desktop apps.
        #[arg(long)]
        desktop_env: bool,
        /// Install and start the background login service immediately after setup.
        #[arg(long)]
        with_service: bool,
    },
    /// Manage the background proxy service for Desktop and IDE agents.
    Service {
        #[arg(value_enum)]
        action: ServiceAction,
        #[arg(long)]
        bind: Option<String>,
        #[arg(long)]
        port: Option<u16>,
    },
    /// List all 16 supported coding agents, transport modes and detection status.
    Agents {
        #[arg(long)]
        json: bool,
    },
    /// Execute stdin/stdout hook mode for supported coding agents.
    Hook {
        agent: String,
        /// Clear cached hook baselines for the current session (used on PreCompact).
        #[arg(long)]
        reset: bool,
    },
    /// Run a deterministic A/B benchmark proving token savings and zero KV-cache breaks.
    Bench {
        #[arg(long)]
        file: Option<PathBuf>,
        #[arg(long, default_value_t = 6)]
        reads: usize,
        #[arg(long)]
        json: bool,
    },
    /// Replay a recorded JSONL API trace to measure savings and verify KV-cache prefix stability.
    Replay {
        trace: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Query live statistics from a running DiffRead proxy daemon.
    Stats {
        #[arg(long)]
        port: Option<u16>,
        #[arg(long)]
        json: bool,
    },
    /// Verify proxy health, autostart, agent configs and upstream connectivity.
    Doctor {
        #[arg(long)]
        fix: bool,
        #[arg(long)]
        json: bool,
    },
    /// Temporarily pause file deduplication without stopping the proxy.
    Pause {
        #[arg(long)]
        port: Option<u16>,
    },
    /// Resume file deduplication on a paused proxy.
    Resume {
        #[arg(long)]
        port: Option<u16>,
    },
    /// Check for a newer release, install it, or toggle auto-update.
    Update {
        #[arg(long)]
        check: bool,
        #[arg(long, conflicts_with = "auto_off")]
        auto_on: bool,
        #[arg(long, conflicts_with = "auto_on")]
        auto_off: bool,
    },
    /// Revert all agent configs, stop the background service and remove DiffRead.
    Uninstall {
        #[arg(long, short = 'y')]
        yes: bool,
    },
}

#[derive(ValueEnum, Debug, Clone, Copy)]
pub enum ServiceAction {
    Install,
    Uninstall,
    Status,
    Start,
    Stop,
}

pub async fn execute() -> i32 {
    let cli = Cli::parse();
    let cfg = Config::load();

    let result = match cli.command {
        Some(Commands::Run { dry_run, port, cmd }) => run_wrapped(cfg, dry_run, port, cmd).await,
        Some(Commands::Proxy {
            bind,
            port,
            dry_run,
        }) => run_proxy(cfg, bind, port, dry_run).await,
        Some(Commands::Setup {
            agent,
            all,
            uninstall,
            non_interactive,
            desktop_env,
            with_service,
        }) => {
            run_setup(
                &cfg,
                agent,
                all,
                uninstall,
                non_interactive,
                desktop_env,
                with_service,
            )
            .await
        }
        Some(Commands::Service { action, bind, port }) => {
            run_service(cfg, action, bind, port).await
        }
        Some(Commands::Agents { json }) => run_agents_list(&cfg, json),
        Some(Commands::Hook { agent, reset }) => run_hook(&agent, reset, &cfg).await,
        Some(Commands::Bench { file, reads, json }) => run_bench(&cfg, file, reads, json),
        Some(Commands::Replay { trace, json }) => run_replay(&cfg, trace, json),
        Some(Commands::Stats { port, json }) => run_stats(&cfg, port, json).await,
        Some(Commands::Doctor { fix, json }) => run_doctor(&cfg, fix, json).await,
        Some(Commands::Pause { port }) => run_pause_cmd(cfg, port, true).await,
        Some(Commands::Resume { port }) => run_pause_cmd(cfg, port, false).await,
        Some(Commands::Update {
            check,
            auto_on,
            auto_off,
        }) => run_update_cmd(cfg, check, auto_on, auto_off).await,
        Some(Commands::Uninstall { yes }) => run_uninstall_cmd(&cfg, yes),
        None if !cli.trailing.is_empty() => run_wrapped(cfg, false, 0, cli.trailing).await,
        None if Term::stdout().is_term() && std::io::stdin().is_terminal() => {
            interactive::run_interactive_hub(cfg).await
        }
        None => {
            eprintln!(
                "error: interactive menu requires a terminal — pass a subcommand or run `diffread --help`"
            );
            return 2;
        }
    };

    match result {
        Ok(code) => code,
        Err(msg) => {
            eprintln!("error: {msg}");
            1
        }
    }
}

async fn run_proxy(
    mut cfg: Config,
    bind: Option<String>,
    port: Option<u16>,
    dry_run: bool,
) -> Result<i32, String> {
    if let Some(b) = bind {
        cfg.bind = b;
    }
    if let Some(p) = port {
        cfg.port = p;
    }
    if dry_run {
        cfg.dry_run = true;
    }

    let ledger = SessionLedger::new_persistent(cfg.clone());
    let state = ProxyState::new(cfg.clone(), ledger)?;
    let (listener, local) = bind_listener(&cfg.bind, cfg.port)
        .await
        .map_err(|e| format!("{e} — choose another port with `--port`"))?;

    let base = format!("http://{local}");
    println!("DiffRead proxy listening on {base}");
    println!("Live inspector: {base}/_diffread");
    println!(
        "Routes: /anthropic  /openai/v1  /gemini  /xai/v1  /deepseek/v1  /moonshot/v1  /zai/v4  /openrouter/v1"
    );
    if cfg.dry_run {
        println!("Mode: dry-run (observing only, request payloads unchanged)");
    }

    serve(listener, state).await?;
    Ok(0)
}

pub(crate) async fn run_wrapped(
    mut cfg: Config,
    dry_run: bool,
    port: u16,
    cmd: Vec<String>,
) -> Result<i32, String> {
    let Some((program, args)) = cmd.split_first() else {
        return Err("missing target command — pass a command like `diffread -- claude`".into());
    };

    if dry_run {
        cfg.dry_run = true;
    }
    cfg.port = port;

    let ledger = SessionLedger::new_persistent(cfg.clone());
    let state = ProxyState::new(cfg.clone(), ledger.clone())?;
    let (listener, local) = bind_listener(&cfg.bind, cfg.port)
        .await
        .map_err(|e| format!("{e} — retry with `--port 0`"))?;

    let proxy_base = format!("http://{local}");
    let env_map = env_vars_for_run(program, &proxy_base);

    let server_handle = tokio::spawn(async move {
        let _ = serve(listener, state).await;
    });

    eprintln!(
        "{} listening on {} · inspector: {}/_diffread",
        style("DiffRead").bold(),
        proxy_base,
        proxy_base
    );

    let mut child_cmd = Command::new(program);
    child_cmd
        .args(args)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    for (k, v) in env_map {
        child_cmd.env(k, v);
    }

    let status = child_cmd.status().await.map_err(|e| {
        format!("could not launch `{program}` ({e}) — verify it is installed and on PATH")
    })?;

    server_handle.abort();

    let snap = ledger.snapshot();
    if snap.total_reads > 0 {
        eprintln!(
            "\nDiffRead summary: {} reads ({} deduped: {} diffs, {} stubs) · saved {} tok ({:.1}%) · KV breaks: {}",
            snap.total_reads,
            snap.total_deduped,
            snap.diffs_served,
            snap.stubs_served,
            snap.total_saved_tokens,
            snap.savings_percent,
            snap.kv_prefix_breaks,
        );
    }

    Ok(status.code().unwrap_or(0))
}

async fn run_service(
    mut cfg: Config,
    action: ServiceAction,
    bind: Option<String>,
    port: Option<u16>,
) -> Result<i32, String> {
    if let Some(b) = bind {
        cfg.bind = b;
    }
    if let Some(p) = port {
        cfg.port = p;
    }
    match action {
        ServiceAction::Install => {
            let msg = service::install_and_start(&cfg).await?;
            println!("{msg}");
        }
        ServiceAction::Uninstall => {
            let msg = service::uninstall(&cfg)?;
            println!("{msg}");
        }
        ServiceAction::Start => {
            let msg = service::start_only(&cfg).await?;
            println!("{msg}");
        }
        ServiceAction::Stop => {
            let msg = service::stop_only()?;
            println!("{msg}");
        }
        ServiceAction::Status => {
            let st = service::status(&cfg).await;
            println!("DiffRead service status");
            println!("  installed: {}", st.installed);
            println!("  running:   {}", st.running);
            println!("  healthy:   {}", st.healthy);
            println!("  endpoint:  {}", st.endpoint);
            println!("  detail:    {}", st.detail);
        }
    }
    Ok(0)
}

async fn run_setup(
    cfg: &Config,
    agent: Option<String>,
    all: bool,
    uninstall: bool,
    non_interactive: bool,
    desktop_env: bool,
    with_service: bool,
) -> Result<i32, String> {
    let selected: Vec<&crate::agents::AgentSpec> = if all {
        AGENTS.iter().collect()
    } else if let Some(name) = agent {
        let spec = find_agent(&name).ok_or_else(|| {
            format!("unknown agent `{name}` — run `diffread agents` to list valid identifiers")
        })?;
        vec![spec]
    } else if non_interactive || !Term::stdout().is_term() {
        let detected: Vec<_> = AGENTS.iter().filter(|a| is_agent_installed(a)).collect();
        if detected.is_empty() {
            return Err(
                "no installed agents detected — specify an agent name or pass `--all`".into(),
            );
        }
        detected
    } else {
        let items: Vec<String> = AGENTS
            .iter()
            .map(|a| {
                let mark = if is_agent_installed(a) {
                    "installed"
                } else {
                    "not found"
                };
                format!(
                    "{:<16} {:<20} {:<18} [{}]",
                    a.display_name,
                    a.surfaces,
                    a.mode.label(),
                    mark
                )
            })
            .collect();
        let defaults: Vec<bool> = AGENTS.iter().map(is_agent_installed).collect();

        let prompt = if uninstall {
            "Select agents to remove DiffRead integration from"
        } else {
            "Select agents to configure with DiffRead"
        };
        let picks = MultiSelect::with_theme(&interactive::diffread_theme())
            .with_prompt(prompt)
            .items(&items)
            .defaults(&defaults)
            .interact()
            .map_err(|e| format!("interactive selection failed: {e}"))?;

        if picks.is_empty() {
            println!("No agents selected.");
            return Ok(0);
        }
        picks.into_iter().map(|i| &AGENTS[i]).collect()
    };

    let has_desktop = selected.iter().any(|s| has_desktop_or_ide_surface(s));

    for spec in &selected {
        let res = if uninstall {
            uninstall_agent(spec)?
        } else {
            install_agent(spec, cfg)?
        };
        let loc = res
            .path
            .map(|p| format!(" ({})", p.display()))
            .unwrap_or_default();
        println!("  {:<15} {}{}", res.agent_id, res.summary, loc);
    }

    if uninstall {
        if desktop_env {
            let msg = service::clear_desktop_gui_env()?;
            println!("  {:<15} {msg}", "desktop-env");
        }
        return Ok(0);
    }

    if desktop_env {
        let vars = collect_gui_env_vars(&selected, cfg);
        let msg = service::set_desktop_gui_env(&vars)?;
        println!("  {:<15} {msg}", "desktop-env");
    }

    if with_service {
        let msg = service::install_and_start(cfg).await?;
        println!("  {:<15} {msg}", "service");
    } else if has_desktop && !service::check_health(cfg).await {
        if !non_interactive && Term::stdout().is_term() {
            let install_now = Confirm::with_theme(&interactive::diffread_theme())
                .with_prompt(
                    "Install and start the DiffRead background service so Desktop apps can connect automatically",
                )
                .default(true)
                .interact()
                .unwrap_or(false);
            if install_now {
                let msg = service::install_and_start(cfg).await?;
                println!("  {:<15} {msg}", "service");
                return Ok(0);
            }
        }
        println!(
            "\nDesktop apps need the local proxy running. Install login autostart with `diffread service install` or start manually with `diffread proxy`."
        );
    } else {
        println!(
            "\nStart the local proxy with `diffread proxy` or wrap a single run with `diffread -- <agent>`."
        );
    }
    Ok(0)
}

pub(crate) fn run_agents_list(cfg: &Config, as_json: bool) -> Result<i32, String> {
    if as_json {
        let rows: Vec<serde_json::Value> = AGENTS
            .iter()
            .map(|a| {
                serde_json::json!({
                    "id": a.id,
                    "name": a.display_name,
                    "surfaces": a.surfaces,
                    "mode": a.mode.label(),
                    "installed": is_agent_installed(a),
                    "default_provider": a.default_provider,
                    "env": a.env_mappings.iter().map(|(k, s)| (*k, format!("{}{}", cfg.base_url(), s))).collect::<std::collections::BTreeMap<_, _>>(),
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&rows).map_err(|e| e.to_string())?
        );
        return Ok(0);
    }

    println!(
        "{:<16} {:<20} {:<18} {:<10} PRIMARY ROUTE",
        "ID", "SURFACES", "MODE", "STATUS"
    );
    println!("{}", "-".repeat(90));
    for a in AGENTS {
        let status = if is_agent_installed(a) {
            "detected"
        } else {
            "available"
        };
        let route = a
            .env_mappings
            .first()
            .map(|(k, s)| format!("{k}={}{s}", cfg.base_url()))
            .unwrap_or_default();
        println!(
            "{:<16} {:<20} {:<18} {:<10} {}",
            a.id,
            a.surfaces,
            a.mode.label(),
            status,
            route
        );
    }
    Ok(0)
}

pub(crate) fn run_bench(
    cfg: &Config,
    file: Option<PathBuf>,
    reads: usize,
    as_json: bool,
) -> Result<i32, String> {
    let report = run_benchmark(file.as_deref(), reads, cfg)?;
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
        );
        return Ok(0);
    }

    println!(
        "DiffRead A/B benchmark: {} ({} lines, {} reads)\n",
        report.file_label, report.line_count, report.total_turns
    );
    println!(
        "{:<6} {:<38} {:<10} {:>10} {:>10} {:>6}",
        "TURN", "SCENARIO", "ACTION", "RAW TOK", "SENT TOK", "KV"
    );
    println!("{}", "-".repeat(86));
    for t in &report.turns {
        println!(
            "#{:<5} {:<38} {:<10} {:>10} {:>10} {:>6}",
            t.turn,
            t.label,
            t.action,
            t.raw_read_tokens,
            t.sent_read_tokens,
            if t.kv_prefix_intact { "OK" } else { "BREAK" }
        );
    }
    println!("{}", "-".repeat(86));
    println!(
        "Cumulative read tokens:  {} raw -> {} with DiffRead (saved {} tok, {:.1}%)",
        report.cumulative_raw_tokens,
        report.cumulative_sent_tokens,
        report.saved_tokens,
        report.savings_percent
    );
    println!(
        "Context runway:          {:.2}x · KV verified turns: {} · KV prefix breaks: {} · Est. saved: ${:.4}",
        report.runway_multiplier,
        report.kv_verified_turns,
        report.kv_prefix_breaks,
        report.est_usd_saved
    );
    Ok(0)
}

fn run_replay(cfg: &Config, trace: PathBuf, as_json: bool) -> Result<i32, String> {
    let snap = replay_trace_file(&trace, cfg)?;
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&snap).map_err(|e| e.to_string())?
        );
        return Ok(0);
    }
    println!("Replay summary for {}", trace.display());
    println!(
        "Reads: {} total ({} deduped: {} diffs, {} stubs)",
        snap.total_reads, snap.total_deduped, snap.diffs_served, snap.stubs_served
    );
    println!(
        "Tokens: {} raw -> {} sent (saved {} tok, {:.1}%)",
        snap.total_raw_tokens,
        snap.total_sent_tokens,
        snap.total_saved_tokens,
        snap.savings_percent
    );
    println!(
        "KV cache: {} verified turns, {} prefix breaks, {} compaction resets",
        snap.kv_verified_turns, snap.kv_prefix_breaks, snap.compaction_resets
    );
    Ok(0)
}

async fn run_stats(cfg: &Config, port: Option<u16>, as_json: bool) -> Result<i32, String> {
    let p = port.unwrap_or(cfg.port);
    let url = format!("http://{}:{p}/_diffread/api/state", cfg.bind);
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(3))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client.get(&url).send().await.map_err(|_| {
        format!("no DiffRead proxy responding at {url} — start it with `diffread proxy`")
    })?;
    let snap: crate::telemetry::DashboardSnapshot = resp
        .json()
        .await
        .map_err(|e| format!("failed to parse stats response: {e}"))?;

    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&snap).map_err(|e| e.to_string())?
        );
        return Ok(0);
    }

    println!("DiffRead live stats ({url})");
    println!(
        "Reads:   {} total ({} deduped: {} diffs, {} stubs)",
        snap.total_reads, snap.total_deduped, snap.diffs_served, snap.stubs_served
    );
    println!(
        "Tokens:  {} raw -> {} sent (saved {} tok, {:.1}%)",
        snap.total_raw_tokens,
        snap.total_sent_tokens,
        snap.total_saved_tokens,
        snap.savings_percent
    );
    println!(
        "KV:      {:.1}% hit · {} verified turns · {} breaks · {} compaction resets",
        snap.kv_cache_hit_percent,
        snap.kv_verified_turns,
        snap.kv_prefix_breaks,
        snap.compaction_resets
    );
    println!(
        "Runway:  {:.2}x · Est. saved: ${:.4} · Sessions: {}",
        snap.runway_multiplier,
        snap.est_usd_saved,
        snap.sessions.len()
    );
    if snap.history.all_time.reads > 0 {
        println!(
            "History: Today {} tok (${:.4}) · 7d {} tok (${:.4}) · All {} tok (${:.4})",
            snap.history.today.saved_tokens,
            snap.history.today.est_usd_saved,
            snap.history.last_7d.saved_tokens,
            snap.history.last_7d.est_usd_saved,
            snap.history.all_time.saved_tokens,
            snap.history.all_time.est_usd_saved,
        );
        if !snap.history.by_agent.is_empty() {
            let parts: Vec<String> = snap
                .history
                .by_agent
                .iter()
                .take(5)
                .map(|a| {
                    format!(
                        "{} {} tok (${:.4})",
                        a.agent, a.saved_tokens, a.est_usd_saved
                    )
                })
                .collect();
            println!("Agents:  {}", parts.join(" · "));
        }
    }
    Ok(0)
}

pub(crate) async fn run_doctor(cfg: &Config, fix: bool, as_json: bool) -> Result<i32, String> {
    let report = doctor::run_diagnostics(cfg).await;
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
        );
        return Ok(if report.healthy { 0 } else { 1 });
    }

    println!("DiffRead Doctor\n");
    for check in &report.checks {
        let tag = match check.level {
            CheckLevel::Ok => style("[OK]  ").green(),
            CheckLevel::Warn => style("[WARN]").yellow(),
            CheckLevel::Fail => style("[FAIL]").red(),
        };
        println!("  {tag} {:<24} {}", check.name, check.detail);
        if let Some(ref hint) = check.fix_hint {
            println!("         -> {}", style(hint).dim());
        }
    }

    if fix && (!report.unconfigured_agent_ids.is_empty() || report.needs_service) {
        println!("\nApplying fixes...");
        for line in doctor::auto_fix(cfg, &report).await {
            println!("  [FIX] {line}");
        }
    } else if report.healthy {
        println!("\nAll checks passed.");
    } else {
        println!("\nRun `diffread doctor --fix` to repair automatically.");
    }

    Ok(0)
}

pub(crate) async fn set_remote_pause(cfg: &Config, paused: bool) -> Result<String, String> {
    Config::set_paused_flag(paused);
    let url = format!("{}/_diffread/api/pause", cfg.base_url());
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
        .map_err(|e| e.to_string())?;
    let proxy_synced = match client
        .post(&url)
        .json(&serde_json::json!({ "paused": paused }))
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => true,
        _ => false,
    };
    if paused {
        if proxy_synced {
            Ok(
                "DiffRead paused (proxy and hooks now pass all file reads through untouched)."
                    .into(),
            )
        } else {
            Ok("DiffRead paused for hooks (~/.diffread/paused set; proxy not running).".into())
        }
    } else if proxy_synced {
        Ok("DiffRead resumed (deduplication active across proxy and hooks).".into())
    } else {
        Ok("DiffRead resumed for hooks (proxy not running).".into())
    }
}

async fn run_pause_cmd(mut cfg: Config, port: Option<u16>, paused: bool) -> Result<i32, String> {
    if let Some(p) = port {
        cfg.port = p;
    }
    let msg = set_remote_pause(&cfg, paused).await?;
    println!("{msg}");
    Ok(0)
}

async fn run_update_cmd(
    mut cfg: Config,
    check_only: bool,
    auto_on: bool,
    auto_off: bool,
) -> Result<i32, String> {
    if auto_on || auto_off {
        cfg.auto_update = auto_on;
        let path = cfg.save()?;
        println!(
            "Auto-update is now {} (saved to {}).",
            if cfg.auto_update { "on" } else { "off" },
            path.display()
        );
        return Ok(0);
    }
    match update::check_latest_release().await? {
        UpdateCheck::UpToDate { current } => {
            println!("DiffRead {current} is already up to date.");
        }
        UpdateCheck::NoPublishedRelease { current } => {
            println!("Running {current}. No newer GitHub release is published yet.");
        }
        UpdateCheck::UpdateAvailable { current, latest } => {
            println!("Update available: {current} -> {latest}");
            if !check_only {
                update::run_self_update()?;
            }
        }
    }
    Ok(0)
}

fn run_uninstall_cmd(cfg: &Config, yes: bool) -> Result<i32, String> {
    if !yes {
        if !Term::stdout().is_term() || !std::io::stdin().is_terminal() {
            return Err("confirmation required — pass `--yes` in non-interactive mode".into());
        }
        let ok = Confirm::with_theme(&interactive::diffread_theme())
            .with_prompt(
                "Revert all agent configs, stop the background service and remove DiffRead",
            )
            .default(false)
            .interact()
            .unwrap_or(false);
        if !ok {
            println!("Cancelled.");
            return Ok(0);
        }
    }
    let notes = update::run_self_uninstall(cfg)?;
    for n in notes {
        println!("  {n}");
    }
    println!("\nDiffRead has been removed.");
    Ok(0)
}
