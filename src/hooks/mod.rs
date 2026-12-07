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

pub async fn run_hook(agent: &str, reset: bool, cfg: &Config) -> Result<i32, String> {
    let mut input_str = String::new();
    std::io::stdin()
        .read_to_string(&mut input_str)
        .map_err(|e| format!("failed to read hook stdin: {e}"))?;

    if input_str.trim().is_empty() {
        if reset {
            emit_allow(agent);
        }
        return Ok(0);
    }

    let payload: Value =
        serde_json::from_str(&input_str).map_err(|e| format!("invalid hook JSON payload: {e}"))?;

    let conversation_id = payload
        .get("conversation_id")
        .or_else(|| payload.get("conversationId"))
        .or_else(|| payload.get("session_id"))
        .or_else(|| payload.get("sessionId"))
        .or_else(|| payload.get("thread_id"))
        .or_else(|| payload.get("threadId"))
        .or_else(|| payload.get("taskId"))
        .or_else(|| payload.get("task_id"))
        .and_then(Value::as_str)
        .unwrap_or("default-hook-session")
        .to_string();

    let model_name = payload
        .get("modelName")
        .or_else(|| payload.get("model"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|m| !m.is_empty() && !m.eq_ignore_ascii_case("auto"))
        .map(String::from);

    if reset {
        let state_path = hook_state_path(&conversation_id);
        if state_path.exists() {
            let _ = std::fs::remove_file(&state_path);
        }
        let event = ReadEvent {
            id: 0,
            timestamp: Utc::now(),
            session_id: format!("hook-{}", short_sha256(conversation_id.as_bytes())),
            agent: agent.to_string(),
            protocol: "hook".to_string(),
            model: model_name,
            turn_index: 0,
            call_id: "pre-compact".into(),
            file_path: "(session compaction)".into(),
            source_tool: "PreCompact".into(),
            action: ReadAction::CompactionReset,
            reason: "cleared hook baselines before context compaction".into(),
            raw_bytes: 0,
            sent_bytes: 0,
            raw_tokens: 0,
            sent_tokens: 0,
            saved_tokens: 0,
            lines_added: 0,
            lines_removed: 0,
            baseline_turn: None,
            dry_run: false,
            kv_preserved: true,
            diff_preview: None,
            raw_preview: None,
        };
        if !post_event_best_effort(cfg, &event).await {
            crate::ledger::append_event_to_history_file(&Config::history_path(), &event);
        }
        emit_allow(agent);
        return Ok(0);
    }

    if payload
        .get("error")
        .and_then(Value::as_str)
        .is_some_and(|e| !e.trim().is_empty())
    {
        emit_allow(agent);
        return Ok(0);
    }

    if Config::is_paused_flag() {
        emit_allow(agent);
        return Ok(0);
    }

    let Some(HookReadRequest {
        file_path,
        offset,
        limit,
        inline_content,
        source_tool,
        call_id: payload_call_id,
    }) = extract_hook_read(agent, &payload)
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
    let call_id = payload_call_id.unwrap_or_else(|| format!("hook-{turn}"));

    let normalized = normalize_file_output(&raw_content, offset);
    let state_key = format!("{file_path}#start={}", normalized.start_line);
    let baseline = state.files.get(&state_key).map(BaselineSnapshot::from);
    let decision = evaluate_read(&file_path, &normalized, baseline.as_ref(), turn, false, cfg);

    let raw_tokens = estimate_tokens(&raw_content);

    let (action, reason, replacement_opt, added, removed, baseline_turn) = match decision {
        DiffDecision::PassThrough { reason } => {
            let is_ignored = matches!(
                reason,
                crate::engine::diff::PassThroughReason::IgnoredByGlob
            );
            if !is_ignored && !normalized.is_binary && normalized.line_count() >= cfg.min_lines {
                state.files.insert(
                    state_key.clone(),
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
                if is_ignored {
                    ReadAction::Passthrough
                } else {
                    ReadAction::Full
                },
                if is_ignored {
                    "ignored by ignore_globs".to_string()
                } else {
                    "baseline snapshot".to_string()
                },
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
            if let Some(entry) = state.files.get_mut(&state_key) {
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
            if let Some(entry) = state.files.get_mut(&state_key) {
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
        model: model_name,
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
    if !post_event_best_effort(cfg, &event).await {
        crate::ledger::append_event_to_history_file(&Config::history_path(), &event);
    }

    if cfg.dry_run {
        emit_allow(agent);
        return Ok(0);
    }

    match replacement_opt {
        None => {
            emit_allow(agent);
            Ok(0)
        }
        Some(msg) => Ok(emit_dedup_response(agent, &msg)),
    }
}

struct HookReadRequest {
    file_path: String,
    offset: Option<usize>,
    limit: Option<usize>,
    inline_content: Option<String>,
    source_tool: String,
    call_id: Option<String>,
}

fn resolve_hook_path(raw: &str, payload: &Value) -> String {
    let normalized = normalize_path(raw);
    let p = Path::new(&normalized);
    if !p.is_absolute()
        && let Some(cwd) = payload.get("cwd").and_then(Value::as_str)
    {
        return normalize_path(&Path::new(cwd).join(p).to_string_lossy());
    }
    normalized
}

fn parse_tool_input_value(val: &Value) -> Value {
    if let Some(s) = val.as_str()
        && let Ok(parsed) = serde_json::from_str::<Value>(s)
    {
        return parsed;
    }
    val.clone()
}

fn extract_hook_read(agent: &str, payload: &Value) -> Option<HookReadRequest> {
    let root_call_id = payload
        .get("tool_use_id")
        .or_else(|| payload.get("toolUseId"))
        .and_then(Value::as_str)
        .map(String::from);
    let root_inline = payload
        .get("inlineContent")
        .and_then(Value::as_str)
        .map(String::from);

    // Cursor beforeReadFile provides file_path and optional content directly at root.
    if let Some(path) = payload.get("file_path").and_then(Value::as_str) {
        let inline_content = payload
            .get("content")
            .and_then(Value::as_str)
            .map(String::from);
        return Some(HookReadRequest {
            file_path: resolve_hook_path(path, payload),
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
            call_id: root_call_id,
        });
    }

    // Antigravity PostToolUse provides camelCase toolCall.{id,name,args}.
    if let Some(tool_call) = payload.get("toolCall") {
        let tool_name = tool_call.get("name").and_then(Value::as_str)?;
        let tool_args = tool_call.get("args").unwrap_or(&Value::Null);
        if tool_args
            .get("ByteOffset")
            .and_then(Value::as_u64)
            .is_some_and(|b| b > 0)
        {
            return None;
        }
        let call_id = tool_call
            .get("id")
            .and_then(Value::as_str)
            .map(String::from)
            .or(root_call_id);
        return match classify_tool_call(tool_name, tool_args) {
            ToolCallKind::FileRead(target) => {
                // Antigravity read_file caps single reads at 800 lines when EndLine is omitted.
                let limit = if agent == "antigravity"
                    && target.source_tool.eq_ignore_ascii_case("read_file")
                    && target.limit.is_none()
                {
                    Some(800)
                } else {
                    target.limit
                };
                Some(HookReadRequest {
                    file_path: resolve_hook_path(&target.path, payload),
                    offset: target.offset,
                    limit,
                    inline_content: None,
                    source_tool: target.source_tool,
                    call_id,
                })
            }
            _ => None,
        };
    }

    // Cline PreToolUse may wrap fields under preToolUse.{toolName,parameters}.
    let tool_container = payload.get("preToolUse").unwrap_or(payload);
    let tool_name = tool_container
        .get("tool_name")
        .or_else(|| tool_container.get("toolName"))
        .and_then(Value::as_str)?;
    let raw_input = tool_container
        .get("tool_input")
        .or_else(|| tool_container.get("toolInput"))
        .or_else(|| tool_container.get("toolArgs"))
        .or_else(|| tool_container.get("parameters"))
        .or_else(|| tool_container.get("input"))
        .unwrap_or(&Value::Null);
    let tool_input = parse_tool_input_value(raw_input);

    match classify_tool_call(tool_name, &tool_input) {
        ToolCallKind::FileRead(target) => Some(HookReadRequest {
            file_path: resolve_hook_path(&target.path, payload),
            offset: target.offset,
            limit: target.limit,
            inline_content: root_inline,
            source_tool: target.source_tool,
            call_id: root_call_id,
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

#[derive(Debug, PartialEq, Eq)]
enum HookActionOutput {
    StdoutJson { body: Value, exit_code: i32 },
    StderrBlock { message: String, exit_code: i32 },
}

fn emit_allow(agent: &str) {
    println!("{}", build_allow_response(agent));
}

fn build_allow_response(agent: &str) -> Value {
    match agent {
        "antigravity" | "claude-code" | "codex" | "factory-droid" | "pi" | "oh-my-pi"
        | "kimi-code" | "grok-build" => json!({}),
        "cursor" => json!({ "permission": "allow" }),
        "github-copilot" => json!({ "permissionDecision": "allow" }),
        "cline" => json!({ "cancel": false }),
        _ => json!({ "continue": true }),
    }
}

fn emit_dedup_response(agent: &str, message: &str) -> i32 {
    match build_dedup_output(agent, message) {
        HookActionOutput::StdoutJson { body, exit_code } => {
            println!("{body}");
            exit_code
        }
        HookActionOutput::StderrBlock { message, exit_code } => {
            eprintln!("{message}");
            exit_code
        }
    }
}

fn build_dedup_output(agent: &str, message: &str) -> HookActionOutput {
    match agent {
        "antigravity" | "pi" | "oh-my-pi" => HookActionOutput::StdoutJson {
            body: json!({ "overwriteResult": message }),
            exit_code: 0,
        },
        "claude-code" | "kimi-code" | "grok-build" => HookActionOutput::StdoutJson {
            body: json!({
                "hookSpecificOutput": {
                    "hookEventName": "PreToolUse",
                    "permissionDecision": "deny",
                    "permissionDecisionReason": message
                }
            }),
            exit_code: 0,
        },
        "codex" | "factory-droid" => HookActionOutput::StderrBlock {
            message: message.to_string(),
            exit_code: 2,
        },
        "cursor" => HookActionOutput::StdoutJson {
            body: json!({
                "permission": "deny",
                "user_message": "DiffRead served cached file delta",
                "agent_message": message
            }),
            exit_code: 0,
        },
        "github-copilot" => HookActionOutput::StdoutJson {
            body: json!({
                "permissionDecision": "deny",
                "permissionDecisionReason": message
            }),
            exit_code: 0,
        },
        "cline" => HookActionOutput::StdoutJson {
            body: json!({
                "cancel": true,
                "errorMessage": message
            }),
            exit_code: 0,
        },
        _ => HookActionOutput::StdoutJson {
            body: json!({
                "decision": "block",
                "reason": message
            }),
            exit_code: 0,
        },
    }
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

async fn post_event_best_effort(cfg: &Config, event: &ReadEvent) -> bool {
    let url = format!("{}/_diffread/api/hook-event", cfg.base_url());
    if let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_millis(500))
        .build()
    {
        return matches!(client.post(url).json(event).send().await, Ok(r) if r.status().is_success());
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_antigravity_post_tool_use_payload_and_response() {
        let payload = json!({
            "conversationId": "conv-123",
            "hookEventName": "PostToolUse",
            "cwd": "/repo",
            "toolCall": {
                "id": "call-42",
                "name": "read_file",
                "args": {
                    "Path": "/repo/src/main.rs",
                    "StartLine": 1,
                    "EndLine": 120
                }
            }
        });

        let req = extract_hook_read("antigravity", &payload).expect("extract antigravity read");
        assert_eq!(req.file_path, "/repo/src/main.rs");
        assert_eq!(req.offset, Some(1));
        assert_eq!(req.limit, Some(120));
        assert_eq!(req.call_id.as_deref(), Some("call-42"));

        assert_eq!(build_allow_response("antigravity"), json!({}));
        assert_eq!(
            build_dedup_output("antigravity", "[DiffRead: unchanged]"),
            HookActionOutput::StdoutJson {
                body: json!({ "overwriteResult": "[DiffRead: unchanged]" }),
                exit_code: 0,
            }
        );
    }

    #[test]
    fn parses_claude_copilot_cline_and_codex_hook_protocols() {
        // Claude Code PreToolUse
        assert_eq!(
            build_dedup_output("claude-code", "delta"),
            HookActionOutput::StdoutJson {
                body: json!({
                    "hookSpecificOutput": {
                        "hookEventName": "PreToolUse",
                        "permissionDecision": "deny",
                        "permissionDecisionReason": "delta"
                    }
                }),
                exit_code: 0,
            }
        );

        // Codex and Factory Droid exit code 2 + stderr
        assert_eq!(
            build_dedup_output("codex", "delta"),
            HookActionOutput::StderrBlock {
                message: "delta".into(),
                exit_code: 2,
            }
        );
        assert_eq!(
            build_dedup_output("factory-droid", "delta"),
            HookActionOutput::StderrBlock {
                message: "delta".into(),
                exit_code: 2,
            }
        );

        // GitHub Copilot stringified toolArgs
        let copilot = json!({
            "sessionId": "s1",
            "toolName": "read_file",
            "toolArgs": "{\"path\":\"/repo/lib.rs\"}"
        });
        let req = extract_hook_read("github-copilot", &copilot).expect("copilot string toolArgs");
        assert_eq!(req.file_path, "/repo/lib.rs");
        assert_eq!(
            build_dedup_output("github-copilot", "delta"),
            HookActionOutput::StdoutJson {
                body: json!({
                    "permissionDecision": "deny",
                    "permissionDecisionReason": "delta"
                }),
                exit_code: 0,
            }
        );

        // Cline nested preToolUse + cancel/errorMessage
        let cline = json!({
            "taskId": "task-9",
            "cwd": "/repo",
            "preToolUse": {
                "toolName": "read_file",
                "parameters": { "path": "src/lib.rs" }
            }
        });
        let creq = extract_hook_read("cline", &cline).expect("cline read");
        assert_eq!(creq.file_path, "/repo/src/lib.rs");
        assert_eq!(build_allow_response("cline"), json!({ "cancel": false }));
        assert_eq!(
            build_dedup_output("cline", "delta"),
            HookActionOutput::StdoutJson {
                body: json!({ "cancel": true, "errorMessage": "delta" }),
                exit_code: 0,
            }
        );
    }

    #[test]
    fn antigravity_default_read_caps_window_at_800_and_skips_byte_offset() {
        let full = json!({
            "toolCall": {
                "id": "c1",
                "name": "read_file",
                "args": { "Path": "/repo/big.rs" }
            }
        });
        let req = extract_hook_read("antigravity", &full).expect("extract default read");
        assert_eq!(req.offset, None);
        assert_eq!(req.limit, Some(800));

        let byte_cont = json!({
            "toolCall": {
                "id": "c2",
                "name": "read_file",
                "args": { "Path": "/repo/big.rs", "ByteOffset": 46080 }
            }
        });
        assert!(extract_hook_read("antigravity", &byte_cont).is_none());
    }
}
