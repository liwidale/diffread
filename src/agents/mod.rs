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
        surfaces: "CLI + IDE + Desktop",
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
        surfaces: "CLI + IDE",
        mode: IntegrationMode::Proxy,
        binaries: &["agy", "antigravity"],
        default_provider: "gemini",
        env_mappings: &[
            ("GOOGLE_GEMINI_BASE_URL", "/gemini"),
            ("ANTHROPIC_BASE_URL", "/anthropic"),
            ("OPENAI_BASE_URL", "/openai/v1"),
        ],
        hook_supported: false,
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
    let exe = current_diffread_command();
    let base = cfg.base_url();

    match spec.id {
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
                summary: "installed beforeReadFile hook".into(),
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
                summary: format!("configured ANTHROPIC_BASE_URL={base}/anthropic"),
                path: Some(path),
            })
        }
        "codex" => {
            let path = home.join(".codex").join("config.toml");
            install_codex_provider(&path, &base)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: format!("added [model_providers.diffread] ({base}/openai/v1)"),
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
                summary: "installed PreToolUse Read hook".into(),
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
                summary: "installed preToolUse hook".into(),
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
            write_env_profiles(cfg)?;
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "wrote proxy endpoints and updated shell profiles".into(),
                path: Some(path),
            })
        }
        _ => {
            let env_path = write_env_profiles(cfg)?;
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

    match spec.id {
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
                if let Some(env) = root.get_mut("env").and_then(Value::as_object_mut)
                    && env
                        .get("ANTHROPIC_BASE_URL")
                        .and_then(Value::as_str)
                        .is_some_and(|u| u.contains("127.0.0.1") || u.contains("localhost"))
                {
                    env.remove("ANTHROPIC_BASE_URL");
                }
                remove_diffread_hooks(&mut root);
                write_json_with_backup(&path, &root)?;
            }
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "removed DiffRead proxy settings from Claude Code".into(),
                path: Some(path),
            })
        }
        "codex" => {
            let path = home.join(".codex").join("config.toml");
            if path.exists() {
                let raw = std::fs::read_to_string(&path)
                    .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
                if let Ok(mut doc) = raw.parse::<toml_edit::DocumentMut>() {
                    if let Some(providers) = doc
                        .get_mut("model_providers")
                        .and_then(|i| i.as_table_mut())
                    {
                        providers.remove("diffread");
                    }
                    std::fs::write(&path, doc.to_string())
                        .map_err(|e| format!("failed to write {}: {e}", path.display()))?;
                }
            }
            Ok(SetupResult {
                agent_id: spec.id.into(),
                summary: "removed [model_providers.diffread] from Codex config".into(),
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
            let data = Config::data_dir();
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

pub fn write_env_profiles(cfg: &Config) -> Result<PathBuf, String> {
    let dir = Config::data_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("failed to create {}: {e}", dir.display()))?;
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

fn install_codex_provider(path: &Path, base: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
    }
    let existing = std::fs::read_to_string(path).unwrap_or_default();
    let mut doc: toml_edit::DocumentMut = existing
        .parse()
        .map_err(|e: toml_edit::TomlError| format!("invalid TOML in {}: {e}", path.display()))?;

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
