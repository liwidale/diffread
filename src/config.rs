use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Balanced,
    Safe,
    MaxSavings,
}

impl Preset {
    pub fn label(self) -> &'static str {
        match self {
            Self::Balanced => "Balanced",
            Self::Safe => "Safe",
            Self::MaxSavings => "Max savings",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub bind: String,
    pub port: u16,
    pub dry_run: bool,
    pub auto_update: bool,
    pub min_lines: usize,
    pub min_bytes: usize,
    pub max_diff_ratio: f64,
    pub context_lines: usize,
    pub loop_breaker_turns: usize,
    pub max_sessions: usize,
    pub max_events: usize,
    pub upstreams: BTreeMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        let mut upstreams = BTreeMap::new();
        upstreams.insert("anthropic".into(), "https://api.anthropic.com".into());
        upstreams.insert("openai".into(), "https://api.openai.com".into());
        upstreams.insert(
            "gemini".into(),
            "https://generativelanguage.googleapis.com".into(),
        );
        upstreams.insert("xai".into(), "https://api.x.ai".into());
        upstreams.insert("deepseek".into(), "https://api.deepseek.com".into());
        upstreams.insert("moonshot".into(), "https://api.moonshot.ai".into());
        upstreams.insert("kimi".into(), "https://api.moonshot.ai".into());
        upstreams.insert("zai".into(), "https://api.z.ai/api/paas".into());
        upstreams.insert("openrouter".into(), "https://openrouter.ai/api".into());
        upstreams.insert("copilot".into(), "https://api.githubcopilot.com".into());

        Self {
            bind: "127.0.0.1".into(),
            port: 4789,
            dry_run: false,
            auto_update: false,
            min_lines: 35,
            min_bytes: 1024,
            max_diff_ratio: 0.38,
            context_lines: 3,
            loop_breaker_turns: 2,
            max_sessions: 256,
            max_events: 1000,
            upstreams,
        }
    }
}

impl Config {
    pub fn data_dir() -> PathBuf {
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".diffread")
    }

    pub fn config_path() -> PathBuf {
        Self::data_dir().join("config.toml")
    }

    pub fn onboarded_marker_path() -> PathBuf {
        Self::data_dir().join(".onboarded")
    }

    pub fn is_first_run() -> bool {
        !Self::onboarded_marker_path().exists() && !Self::config_path().exists()
    }

    pub fn mark_onboarded() {
        let dir = Self::data_dir();
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(Self::onboarded_marker_path(), "1\n");
    }

    pub fn apply_preset(&mut self, preset: Preset) {
        match preset {
            Preset::Balanced => {
                self.min_lines = 35;
                self.min_bytes = 1024;
                self.max_diff_ratio = 0.38;
                self.context_lines = 3;
                self.loop_breaker_turns = 2;
            }
            Preset::Safe => {
                self.min_lines = 60;
                self.min_bytes = 2048;
                self.max_diff_ratio = 0.25;
                self.context_lines = 4;
                self.loop_breaker_turns = 1;
            }
            Preset::MaxSavings => {
                self.min_lines = 20;
                self.min_bytes = 600;
                self.max_diff_ratio = 0.55;
                self.context_lines = 2;
                self.loop_breaker_turns = 3;
            }
        }
    }

    pub fn active_preset_name(&self) -> &'static str {
        if self.min_lines == 35
            && (self.max_diff_ratio - 0.38).abs() < 0.01
            && self.loop_breaker_turns == 2
        {
            "Balanced"
        } else if self.min_lines == 60
            && (self.max_diff_ratio - 0.25).abs() < 0.01
            && self.loop_breaker_turns == 1
        {
            "Safe"
        } else if self.min_lines == 20
            && (self.max_diff_ratio - 0.55).abs() < 0.01
            && self.loop_breaker_turns == 3
        {
            "Max savings"
        } else {
            "Custom"
        }
    }

    pub fn load() -> Self {
        let mut cfg = Self::default();
        let path = Self::config_path();
        if let Ok(raw) = std::fs::read_to_string(&path)
            && let Ok(parsed) = parse_toml_config(&raw)
        {
            cfg.merge(parsed);
        }
        cfg.apply_env();
        cfg
    }

    fn merge(&mut self, other: Config) {
        self.bind = other.bind;
        self.port = other.port;
        self.dry_run = other.dry_run;
        self.auto_update = other.auto_update;
        self.min_lines = other.min_lines;
        self.min_bytes = other.min_bytes;
        self.max_diff_ratio = other.max_diff_ratio;
        self.context_lines = other.context_lines;
        self.loop_breaker_turns = other.loop_breaker_turns;
        self.max_sessions = other.max_sessions;
        self.max_events = other.max_events;
        for (k, v) in other.upstreams {
            self.upstreams.insert(k, v);
        }
    }

    fn apply_env(&mut self) {
        if let Ok(v) = std::env::var("DIFFREAD_BIND")
            && !v.trim().is_empty()
        {
            self.bind = v;
        }
        if let Ok(v) = std::env::var("DIFFREAD_PORT")
            && let Ok(p) = v.parse::<u16>()
        {
            self.port = p;
        }
        if let Ok(v) = std::env::var("DIFFREAD_DRY_RUN") {
            self.dry_run = matches!(v.as_str(), "1" | "true" | "TRUE" | "yes");
        }
        if let Ok(v) = std::env::var("DIFFREAD_AUTO_UPDATE") {
            self.auto_update = matches!(v.as_str(), "1" | "true" | "TRUE" | "yes");
        }
        if let Ok(v) = std::env::var("DIFFREAD_MIN_LINES")
            && let Ok(n) = v.parse::<usize>()
        {
            self.min_lines = n;
        }
        if let Ok(v) = std::env::var("DIFFREAD_MAX_DIFF_RATIO")
            && let Ok(r) = v.parse::<f64>()
            && (0.05..=0.95).contains(&r)
        {
            self.max_diff_ratio = r;
        }
        let upstream_envs = [
            ("anthropic", "DIFFREAD_UPSTREAM_ANTHROPIC"),
            ("openai", "DIFFREAD_UPSTREAM_OPENAI"),
            ("gemini", "DIFFREAD_UPSTREAM_GEMINI"),
            ("xai", "DIFFREAD_UPSTREAM_XAI"),
            ("deepseek", "DIFFREAD_UPSTREAM_DEEPSEEK"),
            ("moonshot", "DIFFREAD_UPSTREAM_MOONSHOT"),
            ("zai", "DIFFREAD_UPSTREAM_ZAI"),
            ("openrouter", "DIFFREAD_UPSTREAM_OPENROUTER"),
            ("copilot", "DIFFREAD_UPSTREAM_COPILOT"),
        ];
        for (key, env_name) in upstream_envs {
            if let Ok(val) = std::env::var(env_name)
                && !val.trim().is_empty()
            {
                self.upstreams
                    .insert(key.into(), val.trim_end_matches('/').into());
            }
        }
    }

    pub fn upstream_url(&self, provider: &str) -> Option<&str> {
        self.upstreams.get(provider).map(String::as_str)
    }

    pub fn base_url(&self) -> String {
        format!("http://{}:{}", self.bind, self.port)
    }

    pub fn save(&self) -> Result<PathBuf, String> {
        let dir = Self::data_dir();
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("failed to create {}: {e}", dir.display()))?;
        let path = Self::config_path();
        let mut out = format!(
            "bind = \"{}\"\n\
             port = {}\n\
             dry_run = {}\n\
             auto_update = {}\n\
             min_lines = {}\n\
             min_bytes = {}\n\
             max_diff_ratio = {:.2}\n\
             context_lines = {}\n\
             loop_breaker_turns = {}\n\n\
             [upstreams]\n",
            self.bind,
            self.port,
            self.dry_run,
            self.auto_update,
            self.min_lines,
            self.min_bytes,
            self.max_diff_ratio,
            self.context_lines,
            self.loop_breaker_turns,
        );
        for (k, v) in &self.upstreams {
            out.push_str(&format!("{k} = \"{v}\"\n"));
        }
        std::fs::write(&path, out)
            .map_err(|e| format!("failed to write {}: {e}", path.display()))?;
        Ok(path)
    }
}

fn parse_toml_config(raw: &str) -> Result<Config, String> {
    let doc: toml_edit::DocumentMut = raw
        .parse()
        .map_err(|e: toml_edit::TomlError| e.to_string())?;
    let mut cfg = Config::default();

    if let Some(v) = doc.get("bind").and_then(|i| i.as_str()) {
        cfg.bind = v.to_string();
    }
    if let Some(v) = doc.get("port").and_then(|i| i.as_integer())
        && let Ok(p) = u16::try_from(v)
    {
        cfg.port = p;
    }
    if let Some(v) = doc.get("dry_run").and_then(|i| i.as_bool()) {
        cfg.dry_run = v;
    }
    if let Some(v) = doc.get("auto_update").and_then(|i| i.as_bool()) {
        cfg.auto_update = v;
    }
    if let Some(v) = doc.get("min_lines").and_then(|i| i.as_integer())
        && let Ok(n) = usize::try_from(v)
    {
        cfg.min_lines = n;
    }
    if let Some(v) = doc.get("min_bytes").and_then(|i| i.as_integer())
        && let Ok(n) = usize::try_from(v)
    {
        cfg.min_bytes = n;
    }
    if let Some(v) = doc.get("max_diff_ratio").and_then(|i| i.as_float()) {
        cfg.max_diff_ratio = v;
    }
    if let Some(v) = doc.get("context_lines").and_then(|i| i.as_integer())
        && let Ok(n) = usize::try_from(v)
    {
        cfg.context_lines = n;
    }
    if let Some(v) = doc.get("loop_breaker_turns").and_then(|i| i.as_integer())
        && let Ok(n) = usize::try_from(v)
    {
        cfg.loop_breaker_turns = n;
    }
    if let Some(table) = doc.get("upstreams").and_then(|i| i.as_table()) {
        for (k, v) in table.iter() {
            if let Some(url) = v.as_str() {
                cfg.upstreams
                    .insert(k.to_string(), url.trim_end_matches('/').to_string());
            }
        }
    }
    Ok(cfg)
}
