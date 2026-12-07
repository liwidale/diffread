use crate::config::Config;
use crate::engine::diff::{BaselineSnapshot, DiffDecision, evaluate_read};
use crate::engine::normalize::{estimate_tokens, normalize_file_output, short_sha256};
use crate::engine::tool_parse::{ToolCallKind, classify_tool_call, normalize_path};
use crate::telemetry::{ReadAction, ReadEvent};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct HookSessionFile {
    conversation_id: String,
    turns: usize,
    files: HashMap<String, StoredBaseline>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredBaseline {
    path: String,
    lines: Vec<String>,
    start_line: usize,
    end_line: usize,
    sha256_short: String,
    turn_index: usize,
    call_id: String,
    edited_since_read_turn: Option<usize>,
    last_dedup_turn: Option<usize>,
    #[serde(default)]
    last_dedup_sha256: Option<String>,
    #[serde(default)]
    latest_diff_sha256: Option<String>,
    #[serde(default)]
    latest_diff_turn: Option<usize>,
    #[serde(default)]
    latest_diff_call_id: Option<String>,
}

impl From<&StoredBaseline> for BaselineSnapshot {
    fn from(s: &StoredBaseline) -> Self {
        Self {
            path: s.path.clone(),
            lines: s.lines.clone(),
            start_line: s.start_line,
            end_line: s.end_line,
            sha256_short: s.sha256_short.clone(),
            turn_index: s.turn_index,
            call_id: s.call_id.clone(),
            edited_since_read_turn: s.edited_since_read_turn,
            last_dedup_turn: s.last_dedup_turn,
            last_dedup_sha256: s.last_dedup_sha256.clone(),
            latest_diff_sha256: s.latest_diff_sha256.clone(),
            latest_diff_turn: s.latest_diff_turn,
            latest_diff_call_id: s.latest_diff_call_id.clone(),
        }
    }
}

pub async fn run_hook(agent: &str, cfg: &Config) -> Result<i32, String> {
    let mut input_str = String::new();
    std::io::stdin()
        .read_to_string(&mut input_str)
        .map_err(|e| format!("failed to read hook stdin: {e}"))?;

    if input_str.trim().is_empty() {
        return Ok(0);
    }

    let payload: Value =
        serde_json::from_str(&input_str).map_err(|e| format!("invalid hook JSON payload: {e}"))?;

    let conversation_id = payload
        .get("conversation_id")
        .or_else(|| payload.get("session_id"))
        .or_else(|| payload.get("thread_id"))
        .and_then(Value::as_str)
        .unwrap_or("default-hook-session")
        .to_string();

    let Some(HookReadRequest {
        file_path,
        offset,
        limit,
        inline_content,
        source_tool,
    }) = extract_hook_read(&payload)
    else {
        emit_allow(agent);
        return Ok(0);
    };

    let raw_content = match inline_content {
        Some(text) => text,
        None => match read_file_window(&file_path, offset, limit) {
            Some(text) => text,
            None => {
                emit_allow(agent);
                return Ok(0);
            }
        },
    };

    let mut state = load_hook_state(&conversation_id);
    state.turns += 1;
    let turn = state.turns;
    let call_id = format!("hook-{turn}");

    let normalized = normalize_file_output(&raw_content, offset);
    let baseline = state.files.get(&file_path).map(BaselineSnapshot::from);
    let decision = evaluate_read(&file_path, &normalized, baseline.as_ref(), turn, false, cfg);

    let raw_tokens = estimate_tokens(&raw_content);

    let (action, reason, replacement_opt, added, removed, baseline_turn) = match decision {
        DiffDecision::PassThrough { .. } => {
            if !normalized.is_binary && normalized.line_count() >= cfg.min_lines {
                state.files.insert(
                    file_path.clone(),
                    StoredBaseline {
                        path: file_path.clone(),
                        lines: normalized.lines.clone(),
                        start_line: normalized.start_line,
                        end_line: normalized.end_line,
                        sha256_short: normalized.sha256_short.clone(),
                        turn_index: turn,
                        call_id: call_id.clone(),
                        edited_since_read_turn: None,
                        last_dedup_turn: None,
                        last_dedup_sha256: None,
                        latest_diff_sha256: None,
                        latest_diff_turn: None,
                        latest_diff_call_id: None,
                    },
                );
            }
            (
                ReadAction::Full,
                "baseline snapshot".to_string(),
                None,
                0,
                0,
                None,
            )
        }
        DiffDecision::UnchangedStub {
            replacement,
            baseline_turn,
            ..
        } => {
            if let Some(entry) = state.files.get_mut(&file_path) {
                entry.last_dedup_turn = Some(turn);
                entry.last_dedup_sha256 = Some(normalized.sha256_short.clone());
            }
            (
                ReadAction::Stub,
                format!("unchanged since turn #{baseline_turn}"),
                Some(replacement),
                0,
                0,
                Some(baseline_turn),
            )
        }
        DiffDecision::UnifiedDiff {
            replacement,
            baseline_turn,
            added,
            removed,
            ..
        } => {
            if let Some(entry) = state.files.get_mut(&file_path) {
                entry.last_dedup_turn = Some(turn);
                entry.last_dedup_sha256 = Some(normalized.sha256_short.clone());
                entry.latest_diff_sha256 = Some(normalized.sha256_short.clone());
                entry.latest_diff_turn = Some(turn);
                entry.latest_diff_call_id = Some(call_id.clone());
            }
            (
                ReadAction::Diff,
                format!("+{added}/-{removed} lines vs turn #{baseline_turn}"),
                Some(replacement),
                added,
                removed,
                Some(baseline_turn),
            )
        }
    };

    let _ = save_hook_state(&state);

    let sent_bytes = replacement_opt
        .as_ref()
        .map_or(raw_content.len(), String::len);
    let sent_tokens = replacement_opt
        .as_ref()
        .map_or(raw_tokens, |s| estimate_tokens(s));
    let saved_tokens = raw_tokens.saturating_sub(sent_tokens);

    let event = ReadEvent {
        id: 0,
        timestamp: Utc::now(),
        session_id: format!("hook-{}", short_sha256(conversation_id.as_bytes())),
        agent: agent.to_string(),
        protocol: "hook".to_string(),
        turn_index: turn,
        call_id,
        file_path,
        source_tool,
        action,
        reason,
        raw_bytes: raw_content.len(),
        sent_bytes,
        raw_tokens,
        sent_tokens,
        saved_tokens,
        lines_added: added,
        lines_removed: removed,
        baseline_turn,
        dry_run: cfg.dry_run,
        kv_preserved: true,
        diff_preview: replacement_opt.clone(),
        raw_preview: None,
    };
    post_event_best_effort(cfg, &event).await;

    if cfg.dry_run {
        emit_allow(agent);
        return Ok(0);
    }

    match replacement_opt {
        None => {
            emit_allow(agent);
            Ok(0)
        }
        Some(msg) => {
            emit_dedup_response(agent, &msg);
            Ok(0)
        }
    }
}

struct HookReadRequest {
    file_path: String,
    offset: Option<usize>,
    limit: Option<usize>,
    inline_content: Option<String>,
    source_tool: String,
}

fn extract_hook_read(payload: &Value) -> Option<HookReadRequest> {
    // Cursor beforeReadFile provides file_path and optional content directly at root.
    if let Some(path) = payload.get("file_path").and_then(Value::as_str) {
        let inline_content = payload
            .get("content")
            .and_then(Value::as_str)
            .map(String::from);
        return Some(HookReadRequest {
            file_path: normalize_path(path),
            offset: payload
                .get("offset")
                .and_then(Value::as_u64)
                .map(|v| v as usize),
            limit: payload
                .get("limit")
                .and_then(Value::as_u64)
                .map(|v| v as usize),
            inline_content,
            source_tool: "beforeReadFile".into(),
        });
    }

    let tool_name = payload
        .get("tool_name")
        .or_else(|| payload.get("toolName"))
        .and_then(Value::as_str)?;
    let tool_input = payload
        .get("tool_input")
        .or_else(|| payload.get("toolInput"))
        .or_else(|| payload.get("input"))
        .unwrap_or(&Value::Null);

    match classify_tool_call(tool_name, tool_input) {
        ToolCallKind::FileRead(target) => Some(HookReadRequest {
            file_path: target.path,
            offset: target.offset,
            limit: target.limit,
            inline_content: None,
            source_tool: target.source_tool,
        }),
        _ => None,
    }
}

fn read_file_window(path: &str, offset: Option<usize>, limit: Option<usize>) -> Option<String> {
    let raw = std::fs::read_to_string(Path::new(path)).ok()?;
    if offset.is_none() && limit.is_none() {
        return Some(raw);
    }
    let start = offset.unwrap_or(1).saturating_sub(1);
    let lines: Vec<&str> = raw.lines().collect();
    if start >= lines.len() {
        return None;
    }
    let end = limit
        .map(|l| (start + l).min(lines.len()))
        .unwrap_or(lines.len());
    Some(lines[start..end].join("\n"))
}

fn emit_allow(agent: &str) {
    let resp = match agent {
        "cursor" => json!({ "permission": "allow" }),
        "github-copilot" => json!({ "permissionDecision": "allow" }),
        _ => json!({ "continue": true }),
    };
    println!("{resp}");
}

fn emit_dedup_response(agent: &str, message: &str) {
    let resp = match agent {
        "cursor" => json!({
            "permission": "deny",
            "user_message": "DiffRead served cached file delta",
            "agent_message": message
        }),
        "github-copilot" => json!({
            "permissionDecision": "deny",
            "permissionDecisionReason": message
        }),
        _ => json!({
            "decision": "block",
            "reason": message
        }),
    };
    println!("{resp}");
}

fn hook_state_path(conversation_id: &str) -> PathBuf {
    let dir = Config::data_dir().join("hooks");
    let hash = short_sha256(conversation_id.as_bytes());
    dir.join(format!("{hash}.json"))
}

fn load_hook_state(conversation_id: &str) -> HookSessionFile {
    let path = hook_state_path(conversation_id);
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| HookSessionFile {
            conversation_id: conversation_id.to_string(),
            turns: 0,
            files: HashMap::new(),
        })
}

fn save_hook_state(state: &HookSessionFile) -> Result<(), String> {
    let path = hook_state_path(&state.conversation_id);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create hook state dir: {e}"))?;
    }
    let tmp = path.with_extension("json.tmp");
    let body = serde_json::to_string(state).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, body).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

async fn post_event_best_effort(cfg: &Config, event: &ReadEvent) {
    let url = format!("{}/_diffread/api/hook-event", cfg.base_url());
    if let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_millis(150))
        .build()
    {
        let _ = client.post(url).json(event).send().await;
    }
}
