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
        mode: IntegrationMode::Proxy,
        binaries: &["codex"],
        default_provider: "openai",
        env_mappings: &[("OPENAI_BASE_URL", "/openai/v1")],
        hook_supported: false,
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
        mode: IntegrationMode::Proxy,
        binaries: &["pi"],
        default_provider: "anthropic",
        env_mappings: &[
            ("ANTHROPIC_BASE_URL", "/anthropic"),
            ("OPENAI_BASE_URL", "/openai/v1"),
            ("GOOGLE_GEMINI_BASE_URL", "/gemini"),
        ],
        hook_supported: false,
    },
    AgentSpec {
        id: "oh-my-pi",
        display_name: "Oh My Pi",
        surfaces: "CLI",
        mode: IntegrationMode::Proxy,
        binaries: &["omp", "oh-my-pi"],
        default_provider: "anthropic",
        env_mappings: &[
            ("ANTHROPIC_BASE_URL", "/anthropic"),
            ("OPENAI_BASE_URL", "/openai/v1"),
            ("GOOGLE_GEMINI_BASE_URL", "/gemini"),
        ],
        hook_supported: false,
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
        mode: IntegrationMode::Proxy,
        binaries: &["grok", "grok-build"],
        default_provider: "xai",
        env_mappings: &[("XAI_BASE_URL", "/xai/v1"), ("OPENAI_BASE_URL", "/xai/v1")],
        hook_supported: false,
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
        mode: IntegrationMode::Proxy,
        binaries: &["kimi", "kimi-code"],
        default_provider: "moonshot",
        env_mappings: &[
            ("KIMI_BASE_URL", "/moonshot/v1"),
            ("MOONSHOT_BASE_URL", "/moonshot/v1"),
            ("ANTHROPIC_BASE_URL", "/moonshot/anthropic"),
            ("OPENAI_BASE_URL", "/moonshot/v1"),
        ],
        hook_supported: false,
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
            "cline" => Some(".cline"),
            "github-copilot" => Some(".copilot"),
            "antigravity" => Some(".gemini/antigravity"),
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
            upsert_hook_entry(hooks, "beforeReadFile", None, &cmd);
            write_json_with_backup(&path, &root)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "installed beforeReadFile hook (CLI + IDE)".into(),
                path: Some(path),
            })
        }
        "claude-code" => {
            let path = home.join(".claude").join("settings.json");
            let mut root = read_json_or_empty(&path)?;
            let obj = ensure_object(&mut root);
            let env = ensure_object(obj.entry("env").or_insert_with(|| json!({})));
            env.insert(
                "ANTHROPIC_BASE_URL".into(),
                Value::String(format!("{base}/anthropic")),
            );
            write_json_with_backup(&path, &root)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: format!("configured ANTHROPIC_BASE_URL={base}/anthropic (CLI + Desktop)"),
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
            let path = home.join(".codex").join("config.toml");
            let state_dir = home.join(".diffread");
            install_codex_provider(&path, &state_dir, &base)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: format!(
                    "activated [model_providers.diffread] ({base}/openai/v1) for CLI + IDE + Desktop"
                ),
                path: Some(path),
            })
        }
        "zcode" => {
            let path = home.join(".zcode").join("settings.json");
            let mut root = read_json_or_empty(&path)?;
            let obj = ensure_object(&mut root);
            let env = ensure_object(obj.entry("env").or_insert_with(|| json!({})));
            env.insert(
                "ZAI_BASE_URL".into(),
                Value::String(format!("{base}/zai/v4")),
            );
            env.insert(
                "OPENAI_BASE_URL".into(),
                Value::String(format!("{base}/zai/v4")),
            );
            env.insert(
                "ANTHROPIC_BASE_URL".into(),
                Value::String(format!("{base}/zai/anthropic")),
            );
            write_json_with_backup(&path, &root)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "configured ZCode env routes in settings.json (CLI + Desktop)".into(),
                path: Some(path),
            })
        }
        "factory-droid" => {
            let path = home.join(".factory").join("settings.json");
            let mut root = read_json_or_empty(&path)?;
            let obj = ensure_object(&mut root);
            let hooks = ensure_object(obj.entry("hooks").or_insert_with(|| json!({})));
            let cmd = format!("{exe} hook factory-droid");
            upsert_hook_entry(hooks, "PreToolUse", Some("Read"), &cmd);
            write_json_with_backup(&path, &root)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "installed PreToolUse Read hook (CLI + IDE)".into(),
                path: Some(path),
            })
        }
        "github-copilot" => {
            let path = home.join(".copilot").join("hooks.json");
            let mut root = read_json_or_empty(&path)?;
            let obj = ensure_object(&mut root);
            obj.entry("version").or_insert_with(|| json!(1));
            let hooks = ensure_object(obj.entry("hooks").or_insert_with(|| json!({})));
            let cmd = format!("{exe} hook github-copilot");
            upsert_hook_entry(hooks, "preToolUse", Some("Read|read_file|view_file"), &cmd);
            write_json_with_backup(&path, &root)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "installed preToolUse hook (CLI + IDE)".into(),
                path: Some(path),
            })
        }
        "cline" => {
            let path = home.join(".cline").join("diffread-proxy.json");
            let payload = json!({
                "anthropicBaseUrl": format!("{base}/anthropic"),
                "openAiBaseUrl": format!("{base}/openai/v1"),
                "openRouterBaseUrl": format!("{base}/openrouter/v1"),
                "hookCommand": format!("{exe} hook cline"),
            });
            write_json_with_backup(&path, &payload)?;
            write_env_profiles_in_dir(&home.join(".diffread"), cfg)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "wrote proxy endpoints and updated shell profiles".into(),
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
            let path = home.join(".codex").join("config.toml");
            let state_dir = home.join(".diffread");
            uninstall_codex_provider(&path, &state_dir)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "removed [model_providers.diffread] and restored previous provider".into(),
                path: Some(path),
            })
        }
        "zcode" => {
            let path = home.join(".zcode").join("settings.json");
            if path.exists() {
                let mut root = read_json_or_empty(&path)?;
                remove_local_env_keys(
                    &mut root,
                    &["ZAI_BASE_URL", "OPENAI_BASE_URL", "ANTHROPIC_BASE_URL"],
                );
                write_json_with_backup(&path, &root)?;
            }
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "removed DiffRead env routes from ZCode".into(),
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
            let path = home.join(".copilot").join("hooks.json");
            if path.exists() {
                let mut root = read_json_or_empty(&path)?;
                remove_diffread_hooks(&mut root);
                write_json_with_backup(&path, &root)?;
            }
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "removed DiffRead hooks from GitHub Copilot".into(),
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
            file_contains(&p, "127.0.0.1") || file_contains(&p, "localhost")
        }
        "opencode" => {
            let p = home.join(".config").join("opencode").join("opencode.json");
            file_contains(&p, "127.0.0.1") || file_contains(&p, "localhost")
        }
        "codex" => file_contains(
            &home.join(".codex").join("config.toml"),
            "model_providers.diffread",
        ),
        "zcode" => {
            let p = home.join(".zcode").join("settings.json");
            file_contains(&p, "127.0.0.1") || file_contains(&p, "localhost")
        }
        "factory-droid" => file_contains(&home.join(".factory").join("settings.json"), "diffread"),
        "github-copilot" => file_contains(&home.join(".copilot").join("hooks.json"), "diffread"),
        "cline" => home.join(".cline").join("diffread-proxy.json").exists(),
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

fn current_diffread_command() -> String {
    std::env::current_exe()
        .ok()
        .map(|p| {
            let s = p.to_string_lossy().to_string();
            if s.contains(' ') {
                format!("\"{s}\"")
            } else {
                s
            }
        })
        .unwrap_or_else(|| "diffread".into())
}

fn install_codex_provider(path: &Path, state_dir: &Path, base: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
    }
    let existing = std::fs::read_to_string(path).unwrap_or_default();
    let mut doc: toml_edit::DocumentMut = existing
        .parse()
        .map_err(|e: toml_edit::TomlError| format!("invalid TOML in {}: {e}", path.display()))?;

    let prev_file = state_dir.join("codex-prev-provider.txt");
    if let Some(prev) = doc.get("model_provider").and_then(|v| v.as_str())
        && prev != "diffread"
    {
        let _ = std::fs::create_dir_all(state_dir);
        let _ = std::fs::write(&prev_file, prev);
    }

    doc["model_provider"] = toml_edit::value("diffread");
    if !doc.contains_key("model_providers") {
        doc["model_providers"] = toml_edit::Item::Table(toml_edit::Table::new());
    }
    let mut tbl = toml_edit::Table::new();
    tbl["name"] = toml_edit::value("DiffRead Local Proxy");
    tbl["base_url"] = toml_edit::value(format!("{base}/openai/v1"));
    tbl["wire_api"] = toml_edit::value("responses");
    tbl["env_key"] = toml_edit::value("OPENAI_API_KEY");
    doc["model_providers"]["diffread"] = toml_edit::Item::Table(tbl);

    if path.exists() {
        let bak = path.with_extension("toml.diffread.bak");
        if !bak.exists() {
            let _ = std::fs::copy(path, bak);
        }
    }
    std::fs::write(path, doc.to_string())
        .map_err(|e| format!("failed to write {}: {e}", path.display()))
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
                "command": command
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
    fn codex_desktop_activates_and_restores_previous_provider() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = Config::default();
        let spec = find_agent("codex").unwrap();

        let codex_dir = tmp.path().join(".codex");
        std::fs::create_dir_all(&codex_dir).unwrap();
        let codex_file = codex_dir.join("config.toml");
        std::fs::write(
            &codex_file,
            "model = \"gpt-5-codex\"\nmodel_provider = \"openai\"\n",
        )
        .unwrap();

        install_agent_in_home(spec, &cfg, tmp.path()).unwrap();
        let installed = std::fs::read_to_string(&codex_file).unwrap();
        assert!(installed.contains("model_provider = \"diffread\""));
        assert!(installed.contains("[model_providers.diffread]"));

        uninstall_agent_in_home(spec, tmp.path()).unwrap();
        let restored = std::fs::read_to_string(&codex_file).unwrap();
        assert!(restored.contains("model_provider = \"openai\""));
        assert!(!restored.contains("[model_providers.diffread]"));
    }

    #[test]
    fn zcode_and_cursor_desktop_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = Config::default();

        let zcode = find_agent("zcode").unwrap();
        install_agent_in_home(zcode, &cfg, tmp.path()).unwrap();
        let z_path = tmp.path().join(".zcode").join("settings.json");
        let z_val: Value =
            serde_json::from_str(&std::fs::read_to_string(&z_path).unwrap()).unwrap();
        assert_eq!(z_val["env"]["ZAI_BASE_URL"], "http://127.0.0.1:4789/zai/v4");
        uninstall_agent_in_home(zcode, tmp.path()).unwrap();
        let z_clean: Value =
            serde_json::from_str(&std::fs::read_to_string(&z_path).unwrap()).unwrap();
        assert!(z_clean["env"].get("ZAI_BASE_URL").is_none());

        let cursor = find_agent("cursor").unwrap();
        install_agent_in_home(cursor, &cfg, tmp.path()).unwrap();
        let c_path = tmp.path().join(".cursor").join("hooks.json");
        let c_val: Value =
            serde_json::from_str(&std::fs::read_to_string(&c_path).unwrap()).unwrap();
        assert_eq!(
            c_val["hooks"]["beforeReadFile"].as_array().unwrap().len(),
            1
        );
        uninstall_agent_in_home(cursor, tmp.path()).unwrap();
        let c_clean: Value =
            serde_json::from_str(&std::fs::read_to_string(&c_path).unwrap()).unwrap();
        assert_eq!(
            c_clean["hooks"]["beforeReadFile"].as_array().unwrap().len(),
            0
        );

        let agy = find_agent("antigravity").unwrap();
        install_agent_in_home(agy, &cfg, tmp.path()).unwrap();
        assert!(is_agent_configured_in_home(agy, tmp.path()));
        let a_path = tmp.path().join(".gemini").join("config").join("hooks.json");
        let a_val: Value =
            serde_json::from_str(&std::fs::read_to_string(&a_path).unwrap()).unwrap();
        assert_eq!(
            a_val["diffread"]["PostToolUse"][0]["matcher"],
            "read_file|view_file"
        );
        uninstall_agent_in_home(agy, tmp.path()).unwrap();
        assert!(!is_agent_configured_in_home(agy, tmp.path()));
    }
}
