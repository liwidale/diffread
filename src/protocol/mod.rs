pub mod anthropic;
pub mod gemini;
pub mod openai;

use crate::config::Config;
use crate::ledger::SessionLedger;
use crate::telemetry::ApiUsageSample;
use http::HeaderMap;
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtocolKind {
    AnthropicMessages,
    OpenAiResponses,
    OpenAiChat,
    GeminiGenerate,
    Passthrough,
}

impl ProtocolKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AnthropicMessages => "anthropic",
            Self::OpenAiResponses => "openai-responses",
            Self::OpenAiChat => "openai-chat",
            Self::GeminiGenerate => "gemini",
            Self::Passthrough => "passthrough",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedRoute {
    pub upstream_base: String,
    pub upstream_path: String,
    pub provider: String,
    pub protocol: ProtocolKind,
    pub agent: String,
}

#[derive(Debug)]
pub struct TransformedRequest {
    pub body: Vec<u8>,
    pub session_id: Option<String>,
    pub modified: bool,
}

pub fn resolve_route(
    path: &str,
    query: Option<&str>,
    headers: &HeaderMap,
    cfg: &Config,
) -> ResolvedRoute {
    let trimmed = path.trim_start_matches('/');
    let mut provider = None;
    let mut rewritten_path = path.to_string();

    if let Some((first, rest)) = trimmed.split_once('/') {
        let lower = first.to_ascii_lowercase();
        if cfg.upstream_url(&lower).is_some() {
            provider = Some(lower);
            rewritten_path = format!("/{rest}");
        }
    } else if cfg.upstream_url(&trimmed.to_ascii_lowercase()).is_some() {
        provider = Some(trimmed.to_ascii_lowercase());
        rewritten_path = "/".to_string();
    }

    let custom_upstream = headers
        .get("x-diffread-upstream")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim_end_matches('/').to_string());

    let protocol = detect_protocol(&rewritten_path);

    let provider_name = provider.unwrap_or_else(|| match protocol {
        ProtocolKind::AnthropicMessages => "anthropic".into(),
        ProtocolKind::GeminiGenerate => "gemini".into(),
        ProtocolKind::OpenAiResponses | ProtocolKind::OpenAiChat | ProtocolKind::Passthrough => {
            if headers.contains_key("x-api-key") && headers.contains_key("anthropic-version") {
                "anthropic".into()
            } else if headers.contains_key("x-goog-api-key") {
                "gemini".into()
            } else {
                "openai".into()
            }
        }
    });

    let upstream_base = custom_upstream.unwrap_or_else(|| {
        cfg.upstream_url(&provider_name)
            .unwrap_or("https://api.openai.com")
            .to_string()
    });

    let full_path = match query {
        Some(q) if !q.is_empty() => format!("{rewritten_path}?{q}"),
        _ => rewritten_path,
    };

    let agent = detect_agent_name(headers, &provider_name, protocol);

    ResolvedRoute {
        upstream_base,
        upstream_path: full_path,
        provider: provider_name,
        protocol,
        agent,
    }
}

pub fn detect_protocol(path: &str) -> ProtocolKind {
    let clean = path.split('?').next().unwrap_or(path);
    if clean.ends_with("/messages") || clean == "/messages" {
        return ProtocolKind::AnthropicMessages;
    }
    if clean.ends_with("/responses") || clean == "/responses" {
        return ProtocolKind::OpenAiResponses;
    }
    if clean.ends_with("/chat/completions") || clean == "/chat/completions" {
        return ProtocolKind::OpenAiChat;
    }
    if clean.contains(":generateContent") || clean.contains(":streamGenerateContent") {
        return ProtocolKind::GeminiGenerate;
    }
    ProtocolKind::Passthrough
}

fn detect_agent_name(headers: &HeaderMap, provider: &str, protocol: ProtocolKind) -> String {
    if let Some(explicit) = headers
        .get("x-diffread-agent")
        .and_then(|v| v.to_str().ok())
        .filter(|s| !s.trim().is_empty())
    {
        return explicit.trim().to_string();
    }

    if let Some(ua) = headers.get("user-agent").and_then(|v| v.to_str().ok()) {
        let lower = ua.to_ascii_lowercase();
        let known = [
            ("claude-code", "claude-code"),
            ("claude-cli", "claude-code"),
            ("opencode", "opencode"),
            ("codex", "codex"),
            ("antigravity", "antigravity"),
            ("copilot", "github-copilot"),
            ("factory", "factory-droid"),
            ("droid", "factory-droid"),
            ("oh-my-pi", "oh-my-pi"),
            ("cline", "cline"),
            ("cursor", "cursor"),
            ("grok", "grok-build"),
            ("kilo", "kilo-code"),
            ("amp", "amp"),
            ("kimi", "kimi-code"),
            ("zcode", "zcode"),
            ("deepseek", "deepseek"),
        ];
        for (needle, label) in known {
            if lower.contains(needle) {
                return label.to_string();
            }
        }
    }

    match provider {
        "xai" => "grok-build".into(),
        "deepseek" => "deepseek".into(),
        "moonshot" | "kimi" => "kimi-code".into(),
        "zai" => "zcode".into(),
        "copilot" => "github-copilot".into(),
        "gemini" => "antigravity".into(),
        _ => match protocol {
            ProtocolKind::AnthropicMessages => "claude-code".into(),
            ProtocolKind::OpenAiResponses => "codex".into(),
            ProtocolKind::GeminiGenerate => "antigravity".into(),
            _ => provider.to_string(),
        },
    }
}

pub fn transform_request(
    protocol: ProtocolKind,
    agent: &str,
    raw_body: &[u8],
    ledger: &SessionLedger,
) -> TransformedRequest {
    if protocol == ProtocolKind::Passthrough || raw_body.is_empty() {
        return TransformedRequest {
            body: raw_body.to_vec(),
            session_id: None,
            modified: false,
        };
    }

    let Ok(mut payload) = serde_json::from_slice::<Value>(raw_body) else {
        return TransformedRequest {
            body: raw_body.to_vec(),
            session_id: None,
            modified: false,
        };
    };

    let (session_id, modified) = match protocol {
        ProtocolKind::AnthropicMessages => {
            anthropic::transform_messages(&mut payload, agent, ledger)
        }
        ProtocolKind::OpenAiResponses => openai::transform_responses(&mut payload, agent, ledger),
        ProtocolKind::OpenAiChat => openai::transform_chat(&mut payload, agent, ledger),
        ProtocolKind::GeminiGenerate => gemini::transform_generate(&mut payload, agent, ledger),
        ProtocolKind::Passthrough => (None, false),
    };

    if !modified {
        return TransformedRequest {
            body: raw_body.to_vec(),
            session_id,
            modified: false,
        };
    }

    match serde_json::to_vec(&payload) {
        Ok(bytes) => TransformedRequest {
            body: bytes,
            session_id,
            modified: true,
        },
        Err(_) => TransformedRequest {
            body: raw_body.to_vec(),
            session_id,
            modified: false,
        },
    }
}

pub fn extract_usage_from_response(protocol: ProtocolKind, bytes: &[u8]) -> Option<ApiUsageSample> {
    match protocol {
        ProtocolKind::AnthropicMessages => anthropic::parse_usage(bytes),
        ProtocolKind::OpenAiResponses | ProtocolKind::OpenAiChat => openai::parse_usage(bytes),
        ProtocolKind::GeminiGenerate => gemini::parse_usage(bytes),
        ProtocolKind::Passthrough => None,
    }
}
