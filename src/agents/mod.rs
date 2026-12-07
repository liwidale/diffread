use crate::config::Config;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationMode {
    Proxy,
    ProxyAndHook,
    HookAndByokProxy,
}

impl IntegrationMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Proxy => "proxy",
            Self::ProxyAndHook => "proxy + hook",
            Self::HookAndByokProxy => "hook + byok proxy",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AgentSpec {
    pub id: &'static str,
    pub display_name: &'static str,
    pub surfaces: &'static str,
    pub mode: IntegrationMode,
    pub binaries: &'static [&'static str],
    pub default_provider: &'static str,
    pub env_mappings: &'static [(&'static str, &'static str)],
    pub hook_supported: bool,
}

pub const AGENTS: &[AgentSpec] = &[
    AgentSpec {
        id: "claude-code",
        display_name: "Claude Code",
        surfaces: "CLI + Desktop",
        mode: IntegrationMode::ProxyAndHook,
        binaries: &["claude"],
        default_provider: "anthropic",
        env_mappings: &[("ANTHROPIC_BASE_URL", "/anthropic")],
        hook_supported: true,
    },
    AgentSpec {
        id: "opencode",
        display_name: "OpenCode",
        surfaces: "CLI + Desktop",
        mode: IntegrationMode::Proxy,
        binaries: &["opencode"],
        default_provider: "anthropic",
        env_mappings: &[
            ("ANTHROPIC_BASE_URL", "/anthropic"),
            ("OPENAI_BASE_URL", "/openai/v1"),
            ("GOOGLE_GEMINI_BASE_URL", "/gemini"),
        ],
        hook_supported: false,
    },
    AgentSpec {
        id: "codex",
        display_name: "Codex",
        surfaces: "CLI + IDE + Desktop",
        mode: IntegrationMode::ProxyAndHook,
        binaries: &["codex"],
        default_provider: "openai",
        env_mappings: &[("OPENAI_BASE_URL", "/openai/v1")],
        hook_supported: true,
    },
    AgentSpec {
        id: "antigravity",
        display_name: "Antigravity",
        surfaces: "CLI + IDE + Desktop",
        mode: IntegrationMode::ProxyAndHook,
        binaries: &["agy", "antigravity"],
        default_provider: "gemini",
        env_mappings: &[
            ("GOOGLE_GEMINI_BASE_URL", "/gemini"),
            ("ANTHROPIC_BASE_URL", "/anthropic"),
            ("OPENAI_BASE_URL", "/openai/v1"),
        ],
        hook_supported: true,
    },
    AgentSpec {
        id: "github-copilot",
        display_name: "GitHub Copilot",
        surfaces: "CLI + IDE",
        mode: IntegrationMode::ProxyAndHook,
        binaries: &["copilot", "gh"],
        default_provider: "copilot",
        env_mappings: &[("OPENAI_BASE_URL", "/copilot")],
        hook_supported: true,
    },
    AgentSpec {
        id: "factory-droid",
        display_name: "Factory Droid",
        surfaces: "CLI + IDE",
        mode: IntegrationMode::ProxyAndHook,
        binaries: &["droid", "factory"],
        default_provider: "anthropic",
        env_mappings: &[
            ("ANTHROPIC_BASE_URL", "/anthropic"),
            ("OPENAI_BASE_URL", "/openai/v1"),
        ],
        hook_supported: true,
    },
    AgentSpec {
        id: "pi",
        display_name: "Pi",
        surfaces: "CLI",
        mode: IntegrationMode::ProxyAndHook,
        binaries: &["pi"],
        default_provider: "anthropic",
        env_mappings: &[
            ("ANTHROPIC_BASE_URL", "/anthropic"),
            ("OPENAI_BASE_URL", "/openai/v1"),
            ("GOOGLE_GEMINI_BASE_URL", "/gemini"),
        ],
        hook_supported: true,
    },
    AgentSpec {
        id: "oh-my-pi",
        display_name: "Oh My Pi",
        surfaces: "CLI",
        mode: IntegrationMode::ProxyAndHook,
        binaries: &["omp", "oh-my-pi"],
        default_provider: "anthropic",
        env_mappings: &[
            ("ANTHROPIC_BASE_URL", "/anthropic"),
            ("OPENAI_BASE_URL", "/openai/v1"),
            ("GOOGLE_GEMINI_BASE_URL", "/gemini"),
        ],
        hook_supported: true,
    },
    AgentSpec {
        id: "cline",
        display_name: "Cline",
        surfaces: "CLI + IDE",
        mode: IntegrationMode::ProxyAndHook,
        binaries: &["cline"],
        default_provider: "anthropic",
        env_mappings: &[
            ("ANTHROPIC_BASE_URL", "/anthropic"),
            ("OPENAI_BASE_URL", "/openai/v1"),
            ("OPENROUTER_BASE_URL", "/openrouter/v1"),
        ],
        hook_supported: true,
    },
    AgentSpec {
        id: "cursor",
        display_name: "Cursor",
        surfaces: "CLI + IDE",
        mode: IntegrationMode::HookAndByokProxy,
        binaries: &["cursor", "cursor-agent"],
        default_provider: "openai",
        env_mappings: &[
            ("OPENAI_BASE_URL", "/openai/v1"),
            ("ANTHROPIC_BASE_URL", "/anthropic"),
        ],
        hook_supported: true,
    },
    AgentSpec {
        id: "grok-build",
        display_name: "Grok Build",
        surfaces: "CLI",
        mode: IntegrationMode::ProxyAndHook,
        binaries: &["grok", "grok-build"],
        default_provider: "xai",
        env_mappings: &[("XAI_BASE_URL", "/xai/v1"), ("OPENAI_BASE_URL", "/xai/v1")],
        hook_supported: true,
    },
    AgentSpec {
        id: "kilo-code",
        display_name: "Kilo Code",
        surfaces: "CLI + IDE",
        mode: IntegrationMode::Proxy,
        binaries: &["kilocode", "kilo"],
        default_provider: "openrouter",
        env_mappings: &[
            ("OPENROUTER_BASE_URL", "/openrouter/v1"),
            ("ANTHROPIC_BASE_URL", "/anthropic"),
            ("OPENAI_BASE_URL", "/openai/v1"),
        ],
        hook_supported: false,
    },
    AgentSpec {
        id: "amp",
        display_name: "Amp",
        surfaces: "CLI",
        mode: IntegrationMode::Proxy,
        binaries: &["amp"],
        default_provider: "anthropic",
        env_mappings: &[
            ("ANTHROPIC_BASE_URL", "/anthropic"),
            ("OPENAI_BASE_URL", "/openai/v1"),
        ],
        hook_supported: false,
    },
    AgentSpec {
        id: "kimi-code",
        display_name: "Kimi Code",
        surfaces: "CLI",
        mode: IntegrationMode::ProxyAndHook,
        binaries: &["kimi", "kimi-code"],
        default_provider: "moonshot",
        env_mappings: &[
            ("KIMI_BASE_URL", "/moonshot/v1"),
            ("MOONSHOT_BASE_URL", "/moonshot/v1"),
            ("ANTHROPIC_BASE_URL", "/moonshot/anthropic"),
            ("OPENAI_BASE_URL", "/moonshot/v1"),
        ],
        hook_supported: true,
    },
    AgentSpec {
        id: "zcode",
        display_name: "ZCode",
        surfaces: "CLI + Desktop",
        mode: IntegrationMode::Proxy,
        binaries: &["zcode"],
        default_provider: "zai",
        env_mappings: &[
            ("ZAI_BASE_URL", "/zai/v4"),
            ("ANTHROPIC_BASE_URL", "/zai/anthropic"),
            ("OPENAI_BASE_URL", "/zai/v4"),
        ],
        hook_supported: false,
    },
    AgentSpec {
        id: "deepseek",
        display_name: "DeepSeek",
        surfaces: "CLI",
        mode: IntegrationMode::Proxy,
        binaries: &["deepseek"],
        default_provider: "deepseek",
        env_mappings: &[
            ("DEEPSEEK_BASE_URL", "/deepseek/v1"),
            ("OPENAI_BASE_URL", "/deepseek/v1"),
            ("ANTHROPIC_BASE_URL", "/deepseek/anthropic"),
        ],
        hook_supported: false,
    },
];

pub fn find_agent(query: &str) -> Option<&'static AgentSpec> {
    let norm = query.trim().to_ascii_lowercase();
    AGENTS.iter().find(|a| {
        a.id == norm
            || a.display_name.to_ascii_lowercase() == norm
            || a.binaries.iter().any(|b| *b == norm)
    })
}

pub fn find_agent_by_command(cmd: &str) -> Option<&'static AgentSpec> {
    let base = Path::new(cmd)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(cmd)
        .to_ascii_lowercase();
    AGENTS
        .iter()
        .find(|a| a.id == base || a.binaries.iter().any(|b| *b == base))
}

pub fn is_agent_installed(spec: &AgentSpec) -> bool {
    for bin in spec.binaries {
        if binary_on_path(bin) {
            return true;
        }
    }
    if let Some(home) = dirs::home_dir() {
        let dir_hint = match spec.id {
            "claude-code" => Some(".claude"),
            "codex" => Some(".codex"),
            "cursor" => Some(".cursor"),
            "opencode" => Some(".config/opencode"),
            "factory-droid" => Some(".factory"),
            "cline" => Some("Documents/Cline"),
            "github-copilot" => Some(".copilot"),
            "antigravity" => Some(".gemini/antigravity"),
            "pi" => Some(".pi"),
            "oh-my-pi" => Some(".omp"),
            "kimi-code" => Some(".kimi-code"),
            "grok-build" => Some(".grok"),
            "kilo-code" => Some(".config/kilo"),
            "zcode" => Some(".zcode"),
            "amp" => Some(".config/amp"),
            _ => None,
        };
        if let Some(rel) = dir_hint
            && home.join(rel).exists()
        {
            return true;
        }
    }
    false
}

pub fn binary_on_path(name: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    let exts: &[&str] = if cfg!(windows) {
        &["", ".exe", ".cmd", ".bat"]
    } else {
        &[""]
    };
    for dir in std::env::split_paths(&path_var) {
        for ext in exts {
            let candidate = dir.join(format!("{name}{ext}"));
            if candidate.is_file() {
                return true;
            }
        }
    }
    false
}

pub fn env_vars_for_run(cmd: &str, proxy_base: &str) -> BTreeMap<String, String> {
    let mut env = BTreeMap::new();
    // Always inject universal provider routes so multi-provider agents route transparently.
    env.insert(
        "ANTHROPIC_BASE_URL".into(),
        format!("{proxy_base}/anthropic"),
    );
    env.insert("OPENAI_BASE_URL".into(), format!("{proxy_base}/openai/v1"));
    env.insert(
        "GOOGLE_GEMINI_BASE_URL".into(),
        format!("{proxy_base}/gemini"),
    );
    env.insert("XAI_BASE_URL".into(), format!("{proxy_base}/xai/v1"));
    env.insert(
        "DEEPSEEK_BASE_URL".into(),
        format!("{proxy_base}/deepseek/v1"),
    );
    env.insert(
        "MOONSHOT_BASE_URL".into(),
        format!("{proxy_base}/moonshot/v1"),
    );
    env.insert("KIMI_BASE_URL".into(), format!("{proxy_base}/moonshot/v1"));
    env.insert("ZAI_BASE_URL".into(), format!("{proxy_base}/zai/v4"));
    env.insert(
        "OPENROUTER_BASE_URL".into(),
        format!("{proxy_base}/openrouter/v1"),
    );

    if let Some(spec) = find_agent_by_command(cmd) {
        for (k, suffix) in spec.env_mappings {
            env.insert((*k).to_string(), format!("{proxy_base}{suffix}"));
        }
    }
    env
}

pub struct SetupResult {
    pub agent_id: String,
    pub summary: String,
    pub path: Option<PathBuf>,
}

pub fn install_agent(spec: &AgentSpec, cfg: &Config) -> Result<SetupResult, String> {
    let home = dirs::home_dir().ok_or_else(|| "could not resolve home directory".to_string())?;
    install_agent_in_home(spec, cfg, &home)
}

pub fn install_agent_in_home(
    spec: &AgentSpec,
    cfg: &Config,
    home: &Path,
) -> Result<SetupResult, String> {
    let exe = current_diffread_command();
    let base = cfg.base_url();

    match spec.id {
        "antigravity" => {
            let path = home.join(".gemini").join("config").join("hooks.json");
            let mut root = read_json_or_empty(&path)?;
            let obj = ensure_object(&mut root);
            obj.insert(
                "diffread".into(),
                json!({
                    "PostToolUse": [
                        {
                            "matcher": "read_file|view_file",
                            "hooks": [
                                {
                                    "type": "command",
                                    "command": format!("{exe} hook antigravity"),
                                    "timeout": 10
                                }
                            ]
                        }
                    ]
                }),
            );
            write_json_with_backup(&path, &root)?;
            write_env_profiles_in_dir(&home.join(".diffread"), cfg)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary:
                    "installed PostToolUse hook in ~/.gemini/config/hooks.json (CLI + IDE + Desktop)"
                        .into(),
                path: Some(path),
            })
        }
        "cursor" => {
            let path = home.join(".cursor").join("hooks.json");
            let mut root = read_json_or_empty(&path)?;
            let obj = ensure_object(&mut root);
            obj.entry("version").or_insert_with(|| json!(1));
            let hooks = ensure_object(obj.entry("hooks").or_insert_with(|| json!({})));
            let cmd = format!("{exe} hook cursor");
            upsert_flat_hook_entry(hooks, "beforeReadFile", &cmd);
            write_json_with_backup(&path, &root)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "installed flat beforeReadFile hook in ~/.cursor/hooks.json (CLI + IDE)"
                    .into(),
                path: Some(path),
            })
        }
        "claude-code" => {
            let path = home.join(".claude").join("settings.json");
            let mut root = read_json_or_empty(&path)?;
            let obj = ensure_object(&mut root);
            let hooks = ensure_object(obj.entry("hooks").or_insert_with(|| json!({})));
            let cmd = format!("{exe} hook claude-code");
            let reset_cmd = format!("{exe} hook claude-code --reset");
            upsert_hook_entry(hooks, "PreToolUse", Some("Read"), &cmd);
            upsert_hook_entry(hooks, "PreCompact", None, &reset_cmd);
            write_json_with_backup(&path, &root)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary:
                    "installed PreToolUse Read + PreCompact hooks in ~/.claude/settings.json (CLI + Desktop, OAuth + API)"
                        .into(),
                path: Some(path),
            })
        }
        "opencode" => {
            let path = home.join(".config").join("opencode").join("opencode.json");
            let mut root = read_json_or_empty(&path)?;
            let obj = ensure_object(&mut root);
            let providers = ensure_object(obj.entry("provider").or_insert_with(|| json!({})));
            for (prov_key, suffix) in [
                ("anthropic", "/anthropic"),
                ("openai", "/openai/v1"),
                ("google", "/gemini"),
            ] {
                let prov_obj =
                    ensure_object(providers.entry(prov_key).or_insert_with(|| json!({})));
                let opts = ensure_object(prov_obj.entry("options").or_insert_with(|| json!({})));
                opts.insert("baseURL".into(), Value::String(format!("{base}{suffix}")));
            }
            write_json_with_backup(&path, &root)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "patched provider baseURLs in opencode.json (CLI + Desktop)".into(),
                path: Some(path),
            })
        }
        "codex" => {
            let hooks_path = home.join(".codex").join("hooks.json");
            let mut root = read_json_or_empty(&hooks_path)?;
            let obj = ensure_object(&mut root);
            let hooks = ensure_object(obj.entry("hooks").or_insert_with(|| json!({})));
            let cmd = format!("{exe} hook codex");
            let reset_cmd = format!("{exe} hook codex --reset");
            upsert_hook_entry(
                hooks,
                "PreToolUse",
                Some("Bash|shell|read_file|view_file"),
                &cmd,
            );
            upsert_hook_entry(hooks, "PreCompact", None, &reset_cmd);
            write_json_with_backup(&hooks_path, &root)?;

            let toml_path = home.join(".codex").join("config.toml");
            enable_codex_hooks_feature(&toml_path)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary:
                    "installed PreToolUse + PreCompact hooks in ~/.codex/hooks.json (CLI + IDE + Desktop, OAuth + API)"
                        .into(),
                path: Some(hooks_path),
            })
        }
        "zcode" => {
            let path = home.join(".zcode").join("cli").join("config.json");
            let mut root = read_json_or_empty(&path)?;
            let obj = ensure_object(&mut root);
            let providers = ensure_object(obj.entry("provider").or_insert_with(|| json!({})));
            let zai = ensure_object(providers.entry("zai").or_insert_with(|| json!({})));
            let opts = ensure_object(zai.entry("options").or_insert_with(|| json!({})));
            opts.insert("baseURL".into(), Value::String(format!("{base}/zai/v4")));
            write_json_with_backup(&path, &root)?;
            write_env_profiles_in_dir(&home.join(".diffread"), cfg)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "configured provider.zai.options.baseURL in ~/.zcode/cli/config.json (CLI + Desktop)".into(),
                path: Some(path),
            })
        }
        "factory-droid" => {
            let path = home.join(".factory").join("settings.json");
            let mut root = read_json_or_empty(&path)?;
            let obj = ensure_object(&mut root);
            let hooks = ensure_object(obj.entry("hooks").or_insert_with(|| json!({})));
            let cmd = format!("{exe} hook factory-droid");
            let reset_cmd = format!("{exe} hook factory-droid --reset");
            upsert_hook_entry(hooks, "PreToolUse", Some("Read"), &cmd);
            upsert_hook_entry(hooks, "PreCompact", None, &reset_cmd);
            write_json_with_backup(&path, &root)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary:
                    "installed PreToolUse Read + PreCompact hooks in ~/.factory/settings.json (CLI + IDE)"
                        .into(),
                path: Some(path),
            })
        }
        "github-copilot" => {
            let path = home.join(".copilot").join("hooks").join("diffread.json");
            let cmd = format!("{exe} hook github-copilot");
            let payload = json!({
                "version": 1,
                "hooks": {
                    "preToolUse": [
                        {
                            "type": "command",
                            "bash": cmd,
                            "powershell": cmd,
                            "timeoutSec": 10
                        }
                    ]
                }
            });
            write_json_with_backup(&path, &payload)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "installed preToolUse hook in ~/.copilot/hooks/diffread.json (CLI + IDE)"
                    .into(),
                path: Some(path),
            })
        }
        "cline" => {
            let path = install_cline_hooks(home)?;
            write_env_profiles_in_dir(&home.join(".diffread"), cfg)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "installed PreToolUse hook in ~/Documents/Cline/Hooks/ (CLI + IDE)".into(),
                path: Some(path),
            })
        }
        "pi" => {
            let path = install_pi_extension(home, ".pi", "pi")?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "installed tool_result extension in ~/.pi/agent/extensions/diffread.ts"
                    .into(),
                path: Some(path),
            })
        }
        "oh-my-pi" => {
            let path = install_pi_extension(home, ".omp", "oh-my-pi")?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "installed tool_result extension in ~/.omp/agent/extensions/diffread.ts"
                    .into(),
                path: Some(path),
            })
        }
        "kimi-code" => {
            let path = home.join(".kimi-code").join("config.toml");
            install_kimi_hook(&path, &format!("{exe} hook kimi-code"))?;
            write_env_profiles_in_dir(&home.join(".diffread"), cfg)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "installed [[hooks]] PreToolUse entry in ~/.kimi-code/config.toml".into(),
                path: Some(path),
            })
        }
        "grok-build" => {
            let path = home.join(".grok").join("hooks").join("diffread.json");
            let mut root = json!({});
            let obj = ensure_object(&mut root);
            let hooks = ensure_object(obj.entry("hooks").or_insert_with(|| json!({})));
            let cmd = format!("{exe} hook grok-build");
            upsert_hook_entry(hooks, "PreToolUse", Some("Read|read_file"), &cmd);
            write_json_with_backup(&path, &root)?;
            write_env_profiles_in_dir(&home.join(".diffread"), cfg)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "installed PreToolUse hook in ~/.grok/hooks/diffread.json".into(),
                path: Some(path),
            })
        }
        "kilo-code" => {
            let path = home.join(".config").join("kilo").join("kilo.jsonc");
            if !path.exists() || read_json_or_empty(&path).is_ok() {
                let mut root = read_json_or_empty(&path)?;
                let obj = ensure_object(&mut root);
                let providers = ensure_object(obj.entry("provider").or_insert_with(|| json!({})));
                let or = ensure_object(providers.entry("openrouter").or_insert_with(|| json!({})));
                let opts = ensure_object(or.entry("options").or_insert_with(|| json!({})));
                opts.insert(
                    "baseURL".into(),
                    Value::String(format!("{base}/openrouter/v1")),
                );
                write_json_with_backup(&path, &root)?;
            }
            write_env_profiles_in_dir(&home.join(".diffread"), cfg)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "configured provider baseURL in ~/.config/kilo/kilo.jsonc (CLI + IDE)"
                    .into(),
                path: Some(path),
            })
        }
        "amp" => {
            let path = home.join(".config").join("amp").join("settings.json");
            let mut root = read_json_or_empty(&path)?;
            let obj = ensure_object(&mut root);
            obj.insert("amp.url".into(), Value::String(format!("{base}/anthropic")));
            write_json_with_backup(&path, &root)?;
            write_env_profiles_in_dir(&home.join(".diffread"), cfg)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "configured amp.url gateway override in ~/.config/amp/settings.json"
                    .into(),
                path: Some(path),
            })
        }
        _ => {
            let env_path = write_env_profiles_in_dir(&home.join(".diffread"), cfg)?;
            let pairs: Vec<String> = spec
                .env_mappings
                .iter()
                .map(|(k, s)| format!("{k}={base}{s}"))
                .collect();
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: format!("updated env profile ({})", pairs.join(", ")),
                path: Some(env_path),
            })
        }
    }
}

pub fn uninstall_agent(spec: &AgentSpec) -> Result<SetupResult, String> {
    let home = dirs::home_dir().ok_or_else(|| "could not resolve home directory".to_string())?;
    uninstall_agent_in_home(spec, &home)
}

pub fn uninstall_agent_in_home(spec: &AgentSpec, home: &Path) -> Result<SetupResult, String> {
    match spec.id {
        "antigravity" => {
            let path = home.join(".gemini").join("config").join("hooks.json");
            if path.exists() {
                let mut root = read_json_or_empty(&path)?;
                if let Some(obj) = root.as_object_mut() {
                    obj.remove("diffread");
                }
                write_json_with_backup(&path, &root)?;
            }
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "removed DiffRead hook from Antigravity hooks.json".into(),
                path: Some(path),
            })
        }
        "cursor" => {
            let path = home.join(".cursor").join("hooks.json");
            if path.exists() {
                let mut root = read_json_or_empty(&path)?;
                remove_diffread_hooks(&mut root);
                write_json_with_backup(&path, &root)?;
            }
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "removed DiffRead entries from Cursor hooks".into(),
                path: Some(path),
            })
        }
        "claude-code" => {
            let path = home.join(".claude").join("settings.json");
            if path.exists() {
                let mut root = read_json_or_empty(&path)?;
                remove_local_env_keys(&mut root, &["ANTHROPIC_BASE_URL"]);
                remove_diffread_hooks(&mut root);
                write_json_with_backup(&path, &root)?;
            }
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "removed DiffRead proxy settings from Claude Code".into(),
                path: Some(path),
            })
        }
        "opencode" => {
            let path = home.join(".config").join("opencode").join("opencode.json");
            if path.exists() {
                let mut root = read_json_or_empty(&path)?;
                if let Some(providers) = root.get_mut("provider").and_then(Value::as_object_mut) {
                    for (_, prov_val) in providers.iter_mut() {
                        if let Some(opts) =
                            prov_val.get_mut("options").and_then(Value::as_object_mut)
                            && opts
                                .get("baseURL")
                                .and_then(Value::as_str)
                                .is_some_and(is_local_proxy_url)
                        {
                            opts.remove("baseURL");
                        }
                    }
                }
                write_json_with_backup(&path, &root)?;
            }
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "removed DiffRead baseURL overrides from OpenCode".into(),
                path: Some(path),
            })
        }
        "codex" => {
            let hooks_path = home.join(".codex").join("hooks.json");
            if hooks_path.exists() {
                let mut root = read_json_or_empty(&hooks_path)?;
                remove_diffread_hooks(&mut root);
                write_json_with_backup(&hooks_path, &root)?;
            }
            let toml_path = home.join(".codex").join("config.toml");
            let state_dir = home.join(".diffread");
            uninstall_codex_provider(&toml_path, &state_dir)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "removed DiffRead hooks from ~/.codex/hooks.json".into(),
                path: Some(hooks_path),
            })
        }
        "zcode" => {
            let path = home.join(".zcode").join("cli").join("config.json");
            if path.exists() {
                let mut root = read_json_or_empty(&path)?;
                remove_local_provider_base_urls(&mut root);
                write_json_with_backup(&path, &root)?;
            }
            let legacy = home.join(".zcode").join("settings.json");
            if legacy.exists() {
                let mut root = read_json_or_empty(&legacy)?;
                remove_local_env_keys(
                    &mut root,
                    &["ZAI_BASE_URL", "OPENAI_BASE_URL", "ANTHROPIC_BASE_URL"],
                );
                write_json_with_backup(&legacy, &root)?;
            }
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "removed DiffRead routes from ZCode".into(),
                path: Some(path),
            })
        }
        "factory-droid" => {
            let path = home.join(".factory").join("settings.json");
            if path.exists() {
                let mut root = read_json_or_empty(&path)?;
                remove_diffread_hooks(&mut root);
                write_json_with_backup(&path, &root)?;
            }
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "removed DiffRead hooks from Factory Droid".into(),
                path: Some(path),
            })
        }
        "github-copilot" => {
            let path = home.join(".copilot").join("hooks").join("diffread.json");
            if path.exists() {
                let _ = std::fs::remove_file(&path);
            }
            let legacy = home.join(".copilot").join("hooks.json");
            if legacy.exists() {
                let mut root = read_json_or_empty(&legacy)?;
                remove_diffread_hooks(&mut root);
                write_json_with_backup(&legacy, &root)?;
            }
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "removed DiffRead hooks from GitHub Copilot".into(),
                path: Some(path),
            })
        }
        "cline" => {
            uninstall_cline_hooks(home);
            let legacy = home.join(".cline").join("diffread-proxy.json");
            if legacy.exists() {
                let _ = std::fs::remove_file(&legacy);
            }
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "removed DiffRead PreToolUse hooks from Cline".into(),
                path: Some(home.join("Documents").join("Cline").join("Hooks")),
            })
        }
        "pi" => {
            let path = home
                .join(".pi")
                .join("agent")
                .join("extensions")
                .join("diffread.ts");
            if path.exists() {
                let _ = std::fs::remove_file(&path);
            }
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "removed DiffRead extension from Pi".into(),
                path: Some(path),
            })
        }
        "oh-my-pi" => {
            let path = home
                .join(".omp")
                .join("agent")
                .join("extensions")
                .join("diffread.ts");
            if path.exists() {
                let _ = std::fs::remove_file(&path);
            }
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "removed DiffRead extension from Oh My Pi".into(),
                path: Some(path),
            })
        }
        "kimi-code" => {
            let path = home.join(".kimi-code").join("config.toml");
            uninstall_kimi_hook(&path)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "removed DiffRead hook from ~/.kimi-code/config.toml".into(),
                path: Some(path),
            })
        }
        "grok-build" => {
            let path = home.join(".grok").join("hooks").join("diffread.json");
            if path.exists() {
                let _ = std::fs::remove_file(&path);
            }
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "removed DiffRead hook from Grok Build".into(),
                path: Some(path),
            })
        }
        "kilo-code" => {
            let path = home.join(".config").join("kilo").join("kilo.jsonc");
            if path.exists()
                && let Ok(mut root) = read_json_or_empty(&path)
            {
                remove_local_provider_base_urls(&mut root);
                write_json_with_backup(&path, &root)?;
            }
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "removed DiffRead baseURL overrides from Kilo Code".into(),
                path: Some(path),
            })
        }
        "amp" => {
            let path = home.join(".config").join("amp").join("settings.json");
            if path.exists() {
                let mut root = read_json_or_empty(&path)?;
                if let Some(obj) = root.as_object_mut()
                    && obj
                        .get("amp.url")
                        .and_then(Value::as_str)
                        .is_some_and(is_local_proxy_url)
                {
                    obj.remove("amp.url");
                }
                write_json_with_backup(&path, &root)?;
            }
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "removed DiffRead amp.url override from Amp".into(),
                path: Some(path),
            })
        }
        _ => {
            let data = home.join(".diffread");
            for file in ["env.sh", "env.ps1"] {
                let p = data.join(file);
                if p.exists() {
                    let _ = std::fs::remove_file(&p);
                }
            }
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "removed DiffRead shell env profiles".into(),
                path: Some(data),
            })
        }
    }
}

pub fn has_desktop_or_ide_surface(spec: &AgentSpec) -> bool {
    spec.surfaces.contains("Desktop") || spec.surfaces.contains("IDE")
}

pub fn is_agent_configured(spec: &AgentSpec) -> bool {
    let Some(home) = dirs::home_dir() else {
        return false;
    };
    is_agent_configured_in_home(spec, &home)
}

pub fn is_agent_configured_in_home(spec: &AgentSpec, home: &Path) -> bool {
    match spec.id {
        "antigravity" => file_contains(
            &home.join(".gemini").join("config").join("hooks.json"),
            "diffread",
        ),
        "cursor" => file_contains(&home.join(".cursor").join("hooks.json"), "diffread"),
        "claude-code" => {
            let p = home.join(".claude").join("settings.json");
            file_contains(&p, "diffread")
                || file_contains(&p, "127.0.0.1")
                || file_contains(&p, "localhost")
        }
        "opencode" => {
            let p = home.join(".config").join("opencode").join("opencode.json");
            file_contains(&p, "127.0.0.1") || file_contains(&p, "localhost")
        }
        "codex" => {
            file_contains(&home.join(".codex").join("hooks.json"), "diffread")
                || file_contains(
                    &home.join(".codex").join("config.toml"),
                    "model_providers.diffread",
                )
        }
        "zcode" => {
            let p = home.join(".zcode").join("cli").join("config.json");
            file_contains(&p, "127.0.0.1") || file_contains(&p, "localhost")
        }
        "factory-droid" => file_contains(&home.join(".factory").join("settings.json"), "diffread"),
        "github-copilot" => {
            home.join(".copilot")
                .join("hooks")
                .join("diffread.json")
                .exists()
                || file_contains(&home.join(".copilot").join("hooks.json"), "diffread")
        }
        "cline" => {
            let dir = home.join("Documents").join("Cline").join("Hooks");
            file_contains(&dir.join("PreToolUse"), "diffread")
                || file_contains(&dir.join("PreToolUse.ps1"), "diffread")
        }
        "pi" => home
            .join(".pi")
            .join("agent")
            .join("extensions")
            .join("diffread.ts")
            .exists(),
        "oh-my-pi" => home
            .join(".omp")
            .join("agent")
            .join("extensions")
            .join("diffread.ts")
            .exists(),
        "kimi-code" => file_contains(&home.join(".kimi-code").join("config.toml"), "diffread"),
        "grok-build" => home
            .join(".grok")
            .join("hooks")
            .join("diffread.json")
            .exists(),
        "kilo-code" => {
            let p = home.join(".config").join("kilo").join("kilo.jsonc");
            file_contains(&p, "127.0.0.1") || file_contains(&p, "localhost")
        }
        "amp" => {
            let p = home.join(".config").join("amp").join("settings.json");
            file_contains(&p, "127.0.0.1") || file_contains(&p, "localhost")
        }
        _ => {
            let dir = home.join(".diffread");
            dir.join("env.sh").exists() || dir.join("env.ps1").exists()
        }
    }
}

fn file_contains(path: &Path, needle: &str) -> bool {
    std::fs::read_to_string(path)
        .map(|s| s.contains(needle))
        .unwrap_or(false)
}

pub fn collect_gui_env_vars(specs: &[&AgentSpec], cfg: &Config) -> BTreeMap<String, String> {
    let base = cfg.base_url();
    let mut vars = BTreeMap::new();
    for spec in specs {
        for (k, suffix) in spec.env_mappings {
            vars.entry((*k).to_string())
                .or_insert_with(|| format!("{base}{suffix}"));
        }
    }
    vars
}

pub fn write_env_profiles(cfg: &Config) -> Result<PathBuf, String> {
    write_env_profiles_in_dir(&Config::data_dir(), cfg)
}

fn write_env_profiles_in_dir(dir: &Path, cfg: &Config) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("failed to create {}: {e}", dir.display()))?;
    let base = cfg.base_url();

    let sh_path = dir.join("env.sh");
    let sh_content = format!(
        "export ANTHROPIC_BASE_URL=\"{base}/anthropic\"\n\
         export OPENAI_BASE_URL=\"{base}/openai/v1\"\n\
         export GOOGLE_GEMINI_BASE_URL=\"{base}/gemini\"\n\
         export XAI_BASE_URL=\"{base}/xai/v1\"\n\
         export DEEPSEEK_BASE_URL=\"{base}/deepseek/v1\"\n\
         export MOONSHOT_BASE_URL=\"{base}/moonshot/v1\"\n\
         export KIMI_BASE_URL=\"{base}/moonshot/v1\"\n\
         export ZAI_BASE_URL=\"{base}/zai/v4\"\n\
         export OPENROUTER_BASE_URL=\"{base}/openrouter/v1\"\n"
    );
    std::fs::write(&sh_path, sh_content)
        .map_err(|e| format!("failed to write {}: {e}", sh_path.display()))?;

    let ps1_path = dir.join("env.ps1");
    let ps1_content = format!(
        "$env:ANTHROPIC_BASE_URL = \"{base}/anthropic\"\n\
         $env:OPENAI_BASE_URL = \"{base}/openai/v1\"\n\
         $env:GOOGLE_GEMINI_BASE_URL = \"{base}/gemini\"\n\
         $env:XAI_BASE_URL = \"{base}/xai/v1\"\n\
         $env:DEEPSEEK_BASE_URL = \"{base}/deepseek/v1\"\n\
         $env:MOONSHOT_BASE_URL = \"{base}/moonshot/v1\"\n\
         $env:KIMI_BASE_URL = \"{base}/moonshot/v1\"\n\
         $env:ZAI_BASE_URL = \"{base}/zai/v4\"\n\
         $env:OPENROUTER_BASE_URL = \"{base}/openrouter/v1\"\n"
    );
    std::fs::write(&ps1_path, ps1_content)
        .map_err(|e| format!("failed to write {}: {e}", ps1_path.display()))?;

    if cfg!(windows) {
        Ok(ps1_path)
    } else {
        Ok(sh_path)
    }
}

fn current_diffread_exe_raw() -> String {
    std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "diffread".into())
}

fn current_diffread_command() -> String {
    let raw = current_diffread_exe_raw();
    if raw.contains(' ') {
        format!("\"{raw}\"")
    } else {
        raw
    }
}

fn enable_codex_hooks_feature(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
    }
    let existing = std::fs::read_to_string(path).unwrap_or_default();
    let mut doc: toml_edit::DocumentMut = existing
        .parse()
        .map_err(|e: toml_edit::TomlError| format!("invalid TOML in {}: {e}", path.display()))?;
    if !doc.contains_key("features") {
        doc["features"] = toml_edit::Item::Table(toml_edit::Table::new());
    }
    doc["features"]["codex_hooks"] = toml_edit::value(true);
    if path.exists() {
        let bak = path.with_extension("toml.diffread.bak");
        if !bak.exists() {
            let _ = std::fs::copy(path, bak);
        }
    }
    std::fs::write(path, doc.to_string())
        .map_err(|e| format!("failed to write {}: {e}", path.display()))
}

fn install_cline_hooks(home: &Path) -> Result<PathBuf, String> {
    let dir = home.join("Documents").join("Cline").join("Hooks");
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("failed to create {}: {e}", dir.display()))?;
    let exe_raw = current_diffread_exe_raw();

    let ps1_path = dir.join("PreToolUse.ps1");
    let ps1_body = format!(
        "$raw = [Console]::In.ReadToEnd()\n\
         if (-not $raw) {{ '{{\"cancel\":false}}'; exit 0 }}\n\
         $raw | & \"{exe_raw}\" hook cline\n"
    );
    std::fs::write(&ps1_path, ps1_body)
        .map_err(|e| format!("failed to write {}: {e}", ps1_path.display()))?;

    let sh_path = dir.join("PreToolUse");
    let sh_body = format!("#!/usr/bin/env bash\nexec \"{exe_raw}\" hook cline\n");
    std::fs::write(&sh_path, sh_body)
        .map_err(|e| format!("failed to write {}: {e}", sh_path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&sh_path, std::fs::Permissions::from_mode(0o755));
    }

    if cfg!(windows) {
        Ok(ps1_path)
    } else {
        Ok(sh_path)
    }
}

fn uninstall_cline_hooks(home: &Path) {
    let dir = home.join("Documents").join("Cline").join("Hooks");
    for name in ["PreToolUse", "PreToolUse.ps1"] {
        let p = dir.join(name);
        if file_contains(&p, "diffread") {
            let _ = std::fs::remove_file(&p);
        }
    }
}

fn install_pi_extension(home: &Path, root_dir: &str, agent_id: &str) -> Result<PathBuf, String> {
    let dir = home.join(root_dir).join("agent").join("extensions");
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("failed to create {}: {e}", dir.display()))?;
    let path = dir.join("diffread.ts");
    let exe_json = serde_json::to_string(&current_diffread_exe_raw())
        .unwrap_or_else(|_| "\"diffread\"".into());
    let script = format!(
        r#"import {{ execFileSync }} from "node:child_process";

const DIFFREAD_BIN = {exe_json};

export default function diffreadExtension(pi: any): void {{
  pi.on("tool_result", async (event: any, ctx: any) => {{
    if (event?.toolName !== "read" || event?.result?.isError) return;
    try {{
      const content = event?.result?.content;
      const text = Array.isArray(content)
        ? content.map((c: any) => (typeof c?.text === "string" ? c.text : "")).join("\n")
        : typeof content === "string"
          ? content
          : "";
      const payload = JSON.stringify({{
        sessionId: ctx?.sessionId ?? ctx?.session?.id ?? "pi-session",
        cwd: ctx?.cwd ?? process.cwd(),
        toolName: "read",
        toolInput: event?.input ?? {{}},
        inlineContent: text || undefined,
      }});
      const out = execFileSync(DIFFREAD_BIN, ["hook", "{agent_id}"], {{
        input: payload,
        encoding: "utf8",
        timeout: 8000,
      }}).trim();
      if (!out) return;
      const parsed = JSON.parse(out);
      if (parsed?.overwriteResult) {{
        return {{ content: [{{ type: "text", text: parsed.overwriteResult }}] }};
      }}
    }} catch {{
      // Fail open on hook errors.
    }}
  }});
}}
"#
    );
    std::fs::write(&path, script)
        .map_err(|e| format!("failed to write {}: {e}", path.display()))?;
    Ok(path)
}

fn install_kimi_hook(path: &Path, command: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
    }
    let existing = std::fs::read_to_string(path).unwrap_or_default();
    let mut doc: toml_edit::DocumentMut = existing
        .parse()
        .map_err(|e: toml_edit::TomlError| format!("invalid TOML in {}: {e}", path.display()))?;

    let hooks = doc
        .entry("hooks")
        .or_insert_with(|| toml_edit::Item::ArrayOfTables(toml_edit::ArrayOfTables::new()));
    if let Some(arr) = hooks.as_array_of_tables_mut() {
        arr.retain(|tbl| {
            !tbl.get("command")
                .and_then(|v| v.as_str())
                .is_some_and(|s| s.contains("diffread"))
        });
        let mut tbl = toml_edit::Table::new();
        tbl["event"] = toml_edit::value("PreToolUse");
        tbl["matcher"] = toml_edit::value("Read|ReadFile|read_file");
        tbl["command"] = toml_edit::value(command);
        tbl["timeout"] = toml_edit::value(10);
        arr.push(tbl);
    }

    if path.exists() {
        let bak = path.with_extension("toml.diffread.bak");
        if !bak.exists() {
            let _ = std::fs::copy(path, bak);
        }
    }
    std::fs::write(path, doc.to_string())
        .map_err(|e| format!("failed to write {}: {e}", path.display()))
}

fn uninstall_kimi_hook(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    if let Ok(mut doc) = raw.parse::<toml_edit::DocumentMut>()
        && let Some(arr) = doc
            .get_mut("hooks")
            .and_then(|h| h.as_array_of_tables_mut())
    {
        arr.retain(|tbl| {
            !tbl.get("command")
                .and_then(|v| v.as_str())
                .is_some_and(|s| s.contains("diffread"))
        });
        std::fs::write(path, doc.to_string())
            .map_err(|e| format!("failed to write {}: {e}", path.display()))?;
    }
    Ok(())
}

fn remove_local_provider_base_urls(root: &mut Value) {
    if let Some(providers) = root.get_mut("provider").and_then(Value::as_object_mut) {
        for (_, prov_val) in providers.iter_mut() {
            if let Some(opts) = prov_val.get_mut("options").and_then(Value::as_object_mut)
                && opts
                    .get("baseURL")
                    .and_then(Value::as_str)
                    .is_some_and(is_local_proxy_url)
            {
                opts.remove("baseURL");
            }
        }
    }
}

fn uninstall_codex_provider(path: &Path, state_dir: &Path) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    if let Ok(mut doc) = raw.parse::<toml_edit::DocumentMut>() {
        if doc.get("model_provider").and_then(|v| v.as_str()) == Some("diffread") {
            let prev_file = state_dir.join("codex-prev-provider.txt");
            if let Ok(prev) = std::fs::read_to_string(&prev_file)
                && !prev.trim().is_empty()
            {
                doc["model_provider"] = toml_edit::value(prev.trim());
            } else {
                doc.remove("model_provider");
            }
            let _ = std::fs::remove_file(prev_file);
        }
        if let Some(providers) = doc
            .get_mut("model_providers")
            .and_then(|i| i.as_table_mut())
        {
            providers.remove("diffread");
        }
        std::fs::write(path, doc.to_string())
            .map_err(|e| format!("failed to write {}: {e}", path.display()))?;
    }
    Ok(())
}

fn is_local_proxy_url(url: &str) -> bool {
    url.contains("127.0.0.1") || url.contains("localhost")
}

fn remove_local_env_keys(root: &mut Value, keys: &[&str]) {
    if let Some(env) = root.get_mut("env").and_then(Value::as_object_mut) {
        for key in keys {
            if env
                .get(*key)
                .and_then(Value::as_str)
                .is_some_and(is_local_proxy_url)
            {
                env.remove(*key);
            }
        }
    }
}

fn read_json_or_empty(path: &Path) -> Result<Value, String> {
    if !path.exists() {
        return Ok(json!({}));
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    if raw.trim().is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_str(&raw).map_err(|e| format!("invalid JSON in {}: {e}", path.display()))
}

fn ensure_object(val: &mut Value) -> &mut Map<String, Value> {
    if !val.is_object() {
        *val = json!({});
    }
    val.as_object_mut().expect("object ensured")
}

fn upsert_flat_hook_entry(hooks_obj: &mut Map<String, Value>, event_name: &str, command: &str) {
    let entry = hooks_obj.entry(event_name).or_insert_with(|| json!([]));
    if !entry.is_array() {
        *entry = json!([]);
    }
    let arr = entry.as_array_mut().expect("array ensured");
    arr.retain(|item| {
        !serde_json::to_string(item)
            .unwrap_or_default()
            .contains("diffread")
    });
    arr.push(json!({ "command": command }));
}

fn upsert_hook_entry(
    hooks_obj: &mut Map<String, Value>,
    event_name: &str,
    matcher: Option<&str>,
    command: &str,
) {
    let entry = hooks_obj.entry(event_name).or_insert_with(|| json!([]));
    if !entry.is_array() {
        *entry = json!([]);
    }
    let arr = entry.as_array_mut().expect("array ensured");
    arr.retain(|item| {
        !serde_json::to_string(item)
            .unwrap_or_default()
            .contains("diffread")
    });

    let mut new_entry = Map::new();
    if let Some(m) = matcher {
        new_entry.insert("matcher".into(), Value::String(m.into()));
    }
    new_entry.insert(
        "hooks".into(),
        json!([
            {
                "type": "command",
                "command": command,
                "timeout": 10
            }
        ]),
    );
    arr.push(Value::Object(new_entry));
}

fn remove_diffread_hooks(root: &mut Value) {
    if let Some(hooks) = root.get_mut("hooks").and_then(Value::as_object_mut) {
        for (_, val) in hooks.iter_mut() {
            if let Some(arr) = val.as_array_mut() {
                arr.retain(|item| {
                    !serde_json::to_string(item)
                        .unwrap_or_default()
                        .contains("diffread")
                });
            }
        }
    }
}

fn write_json_with_backup(path: &Path, val: &Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
    }
    if path.exists() {
        let bak = path.with_extension("json.diffread.bak");
        if !bak.exists() {
            let _ = std::fs::copy(path, bak);
        }
    }
    let pretty =
        serde_json::to_string_pretty(val).map_err(|e| format!("failed to serialize JSON: {e}"))?;
    std::fs::write(path, format!("{pretty}\n"))
        .map_err(|e| format!("failed to write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opencode_desktop_install_and_clean_uninstall() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = Config::default();
        let spec = find_agent("opencode").unwrap();

        let oc_dir = tmp.path().join(".config").join("opencode");
        std::fs::create_dir_all(&oc_dir).unwrap();
        let oc_file = oc_dir.join("opencode.json");
        std::fs::write(
            &oc_file,
            r#"{"theme":"dark","provider":{"anthropic":{"options":{"apiKey":"sk-keep"}}}}"#,
        )
        .unwrap();

        install_agent_in_home(spec, &cfg, tmp.path()).unwrap();
        let installed: Value =
            serde_json::from_str(&std::fs::read_to_string(&oc_file).unwrap()).unwrap();
        assert_eq!(installed["theme"], "dark");
        assert_eq!(
            installed["provider"]["anthropic"]["options"]["apiKey"],
            "sk-keep"
        );
        assert_eq!(
            installed["provider"]["anthropic"]["options"]["baseURL"],
            "http://127.0.0.1:4789/anthropic"
        );
        assert_eq!(
            installed["provider"]["openai"]["options"]["baseURL"],
            "http://127.0.0.1:4789/openai/v1"
        );

        uninstall_agent_in_home(spec, tmp.path()).unwrap();
        let cleaned: Value =
            serde_json::from_str(&std::fs::read_to_string(&oc_file).unwrap()).unwrap();
        assert_eq!(
            cleaned["provider"]["anthropic"]["options"]["apiKey"],
            "sk-keep"
        );
        assert!(
            cleaned["provider"]["anthropic"]["options"]
                .get("baseURL")
                .is_none()
        );
    }

    #[test]
    fn codex_and_claude_install_native_hooks_without_breaking_oauth() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = Config::default();

        // Codex: hooks.json + codex_hooks feature, preserves existing model_provider.
        let codex = find_agent("codex").unwrap();
        let codex_dir = tmp.path().join(".codex");
        std::fs::create_dir_all(&codex_dir).unwrap();
        let codex_toml = codex_dir.join("config.toml");
        std::fs::write(&codex_toml, "model = \"gpt-5-codex\"\n").unwrap();

        install_agent_in_home(codex, &cfg, tmp.path()).unwrap();
        assert!(is_agent_configured_in_home(codex, tmp.path()));
        let hooks_val: Value =
            serde_json::from_str(&std::fs::read_to_string(codex_dir.join("hooks.json")).unwrap())
                .unwrap();
        assert_eq!(
            hooks_val["hooks"]["PreToolUse"][0]["matcher"],
            "Bash|shell|read_file|view_file"
        );
        let toml_text = std::fs::read_to_string(&codex_toml).unwrap();
        assert!(toml_text.contains("codex_hooks = true"));
        assert!(!toml_text.contains("model_provider = \"diffread\""));

        uninstall_agent_in_home(codex, tmp.path()).unwrap();
        assert!(!is_agent_configured_in_home(codex, tmp.path()));

        // Claude Code (CLI + Desktop): PreToolUse Read hook in ~/.claude/settings.json.
        let claude = find_agent("claude-code").unwrap();
        install_agent_in_home(claude, &cfg, tmp.path()).unwrap();
        assert!(is_agent_configured_in_home(claude, tmp.path()));
        let c_val: Value = serde_json::from_str(
            &std::fs::read_to_string(tmp.path().join(".claude").join("settings.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(c_val["hooks"]["PreToolUse"][0]["matcher"], "Read");
        assert!(c_val.get("env").is_none());

        uninstall_agent_in_home(claude, tmp.path()).unwrap();
        assert!(!is_agent_configured_in_home(claude, tmp.path()));
    }

    #[test]
    fn all_hook_and_config_adapters_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = Config::default();

        // Cursor flat beforeReadFile schema
        let cursor = find_agent("cursor").unwrap();
        install_agent_in_home(cursor, &cfg, tmp.path()).unwrap();
        let c_val: Value = serde_json::from_str(
            &std::fs::read_to_string(tmp.path().join(".cursor").join("hooks.json")).unwrap(),
        )
        .unwrap();
        assert!(
            c_val["hooks"]["beforeReadFile"][0]["command"]
                .as_str()
                .unwrap()
                .contains("hook cursor")
        );
        uninstall_agent_in_home(cursor, tmp.path()).unwrap();
        assert!(!is_agent_configured_in_home(cursor, tmp.path()));

        // GitHub Copilot ~/.copilot/hooks/diffread.json with bash + powershell
        let copilot = find_agent("github-copilot").unwrap();
        install_agent_in_home(copilot, &cfg, tmp.path()).unwrap();
        assert!(is_agent_configured_in_home(copilot, tmp.path()));
        let gh_val: Value = serde_json::from_str(
            &std::fs::read_to_string(
                tmp.path()
                    .join(".copilot")
                    .join("hooks")
                    .join("diffread.json"),
            )
            .unwrap(),
        )
        .unwrap();
        assert!(gh_val["hooks"]["preToolUse"][0]["bash"].is_string());
        assert!(gh_val["hooks"]["preToolUse"][0]["powershell"].is_string());
        uninstall_agent_in_home(copilot, tmp.path()).unwrap();
        assert!(!is_agent_configured_in_home(copilot, tmp.path()));

        // Remaining hook and config agents roundtrip cleanly
        for id in [
            "antigravity",
            "cline",
            "factory-droid",
            "pi",
            "oh-my-pi",
            "kimi-code",
            "grok-build",
            "zcode",
            "kilo-code",
            "amp",
        ] {
            let spec = find_agent(id).unwrap();
            install_agent_in_home(spec, &cfg, tmp.path()).unwrap();
            assert!(
                is_agent_configured_in_home(spec, tmp.path()),
                "{id} should be configured after install"
            );
            uninstall_agent_in_home(spec, tmp.path()).unwrap();
            assert!(
                !is_agent_configured_in_home(spec, tmp.path()),
                "{id} should be clean after uninstall"
            );
        }
    }
}
