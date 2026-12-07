use crate::engine::tool_parse::{FileReadTarget, ToolCallKind, classify_tool_call};
use crate::ledger::{FileReadInput, SessionLedger, hash_json_value};
use crate::telemetry::ApiUsageSample;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub fn transform_responses(
    payload: &mut Value,
    agent: &str,
    ledger: &SessionLedger,
) -> (Option<String>, bool) {
    let instr = payload
        .get("instructions")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let first_input = payload
        .get("input")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .map(extract_item_text)
        .unwrap_or_default();

    let session_id = SessionLedger::derive_session_id("openai-responses", &[instr, &first_input]);

    let Some(items) = payload.get("input").and_then(Value::as_array) else {
        return (Some(session_id), false);
    };

    let mut read_targets: HashMap<String, FileReadTarget> = HashMap::new();
    let mut mutated_paths: HashSet<String> = HashSet::new();
    let mut active_call_ids: HashSet<String> = HashSet::new();
    let mut reads: Vec<FileReadInput> = Vec::new();

    for item in items {
        let item_type = item.get("type").and_then(Value::as_str).unwrap_or_default();
        if matches!(item_type, "function_call" | "custom_tool_call") {
            let Some(call_id) = item
                .get("call_id")
                .or_else(|| item.get("id"))
                .and_then(Value::as_str)
            else {
                continue;
            };
            let name = item.get("name").and_then(Value::as_str).unwrap_or_default();
            let args_val = parse_arguments(item.get("arguments").or_else(|| item.get("input")));
            match classify_tool_call(name, &args_val) {
                ToolCallKind::FileRead(target) => {
                    read_targets.insert(call_id.to_string(), target);
                }
                ToolCallKind::FileMutation(m) => {
                    mutated_paths.insert(m.path);
                }
                ToolCallKind::Other => {}
            }
        } else if matches!(
            item_type,
            "function_call_output" | "custom_tool_call_output"
        ) {
            let Some(call_id) = item.get("call_id").and_then(Value::as_str) else {
                continue;
            };
            active_call_ids.insert(call_id.to_string());
            if let Some(target) = read_targets.get(call_id)
                && let Some(raw_text) = extract_output_text(item.get("output"))
            {
                reads.push(FileReadInput {
                    call_id: call_id.to_string(),
                    path: target.path.clone(),
                    source_tool: target.source_tool.clone(),
                    offset: target.offset,
                    raw_content: raw_text,
                });
            }
        }
    }

    let outcome = ledger.process_reads(
        &session_id,
        agent,
        "openai-responses",
        &active_call_ids,
        &mutated_paths,
        &reads,
    );

    let mut modified = false;
    if !outcome.replacements.is_empty()
        && let Some(items_mut) = payload.get_mut("input").and_then(Value::as_array_mut)
    {
        for item in items_mut.iter_mut() {
            let item_type = item.get("type").and_then(Value::as_str).unwrap_or_default();
            if !matches!(
                item_type,
                "function_call_output" | "custom_tool_call_output"
            ) {
                continue;
            }
            let Some(call_id) = item
                .get("call_id")
                .and_then(Value::as_str)
                .map(String::from)
            else {
                continue;
            };
            if let Some(replacement) = outcome.replacements.get(&call_id) {
                replace_output_field(item, "output", replacement);
                modified = true;
            }
        }
    }

    if let Some(items_after) = payload.get("input").and_then(Value::as_array) {
        let hashes: Vec<String> = items_after.iter().map(hash_json_value).collect();
        ledger.verify_prefix_integrity(&session_id, &hashes);
    }

    (Some(session_id), modified)
}

pub fn transform_chat(
    payload: &mut Value,
    agent: &str,
    ledger: &SessionLedger,
) -> (Option<String>, bool) {
    let Some(messages) = payload.get("messages").and_then(Value::as_array) else {
        return (None, false);
    };

    let first_sys = messages
        .iter()
        .find(|m| {
            matches!(
                m.get("role").and_then(Value::as_str),
                Some("system" | "developer")
            )
        })
        .map(extract_item_text)
        .unwrap_or_default();
    let first_user = messages
        .iter()
        .find(|m| m.get("role").and_then(Value::as_str) == Some("user"))
        .map(extract_item_text)
        .unwrap_or_default();

    let session_id = SessionLedger::derive_session_id("openai-chat", &[&first_sys, &first_user]);

    let mut read_targets: HashMap<String, FileReadTarget> = HashMap::new();
    let mut mutated_paths: HashSet<String> = HashSet::new();
    let mut active_call_ids: HashSet<String> = HashSet::new();
    let mut reads: Vec<FileReadInput> = Vec::new();

    for msg in messages {
        let role = msg.get("role").and_then(Value::as_str).unwrap_or_default();
        if role == "assistant"
            && let Some(calls) = msg.get("tool_calls").and_then(Value::as_array)
        {
            for call in calls {
                let Some(id) = call.get("id").and_then(Value::as_str) else {
                    continue;
                };
                let func = call.get("function").unwrap_or(&Value::Null);
                let name = func.get("name").and_then(Value::as_str).unwrap_or_default();
                let args = parse_arguments(func.get("arguments"));
                match classify_tool_call(name, &args) {
                    ToolCallKind::FileRead(target) => {
                        read_targets.insert(id.to_string(), target);
                    }
                    ToolCallKind::FileMutation(m) => {
                        mutated_paths.insert(m.path);
                    }
                    ToolCallKind::Other => {}
                }
            }
        } else if role == "tool" {
            let Some(call_id) = msg.get("tool_call_id").and_then(Value::as_str) else {
                continue;
            };
            active_call_ids.insert(call_id.to_string());
            if let Some(target) = read_targets.get(call_id)
                && let Some(raw_text) = extract_output_text(msg.get("content"))
            {
                reads.push(FileReadInput {
                    call_id: call_id.to_string(),
                    path: target.path.clone(),
                    source_tool: target.source_tool.clone(),
                    offset: target.offset,
                    raw_content: raw_text,
                });
            }
        }
    }

    let outcome = ledger.process_reads(
        &session_id,
        agent,
        "openai-chat",
        &active_call_ids,
        &mutated_paths,
        &reads,
    );

    let mut modified = false;
    if !outcome.replacements.is_empty()
        && let Some(msgs_mut) = payload.get_mut("messages").and_then(Value::as_array_mut)
    {
        for msg in msgs_mut.iter_mut() {
            if msg.get("role").and_then(Value::as_str) != Some("tool") {
                continue;
            }
            let Some(call_id) = msg
                .get("tool_call_id")
                .and_then(Value::as_str)
                .map(String::from)
            else {
                continue;
            };
            if let Some(replacement) = outcome.replacements.get(&call_id) {
                replace_output_field(msg, "content", replacement);
                modified = true;
            }
        }
    }

    if let Some(msgs_after) = payload.get("messages").and_then(Value::as_array) {
        let hashes: Vec<String> = msgs_after.iter().map(hash_json_value).collect();
        ledger.verify_prefix_integrity(&session_id, &hashes);
    }

    (Some(session_id), modified)
}

fn parse_arguments(val: Option<&Value>) -> Value {
    match val {
        Some(Value::String(s)) => serde_json::from_str(s).unwrap_or(Value::Null),
        Some(other) => other.clone(),
        None => Value::Null,
    }
}

fn extract_item_text(item: &Value) -> String {
    match item.get("content") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(|p| p.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => item
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
    }
}

fn extract_output_text(val: Option<&Value>) -> Option<String> {
    match val {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Array(arr)) => {
            let texts: Vec<&str> = arr
                .iter()
                .filter_map(|p| p.get("text").and_then(Value::as_str))
                .collect();
            if texts.is_empty() {
                None
            } else {
                Some(texts.join("\n"))
            }
        }
        _ => None,
    }
}

fn replace_output_field(obj: &mut Value, field: &str, replacement: &str) {
    match obj.get_mut(field) {
        Some(Value::String(s)) => *s = replacement.to_string(),
        Some(Value::Array(arr)) => {
            *arr = vec![serde_json::json!({
                "type": "input_text",
                "text": replacement,
            })];
        }
        _ => {}
    }
}

pub fn parse_usage(bytes: &[u8]) -> Option<ApiUsageSample> {
    if let Ok(json) = serde_json::from_slice::<Value>(bytes)
        && let Some(sample) = extract_openai_usage(&json)
    {
        return Some(sample);
    }

    let text = std::str::from_utf8(bytes).ok()?;
    let mut latest: Option<ApiUsageSample> = None;

    for line in text.lines() {
        let Some(data) = line.strip_prefix("data:") else {
            continue;
        };
        let trimmed = data.trim();
        if trimmed.is_empty() || trimmed == "[DONE]" {
            continue;
        }
        let Ok(ev) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        if let Some(resp) = ev.get("response")
            && let Some(s) = extract_openai_usage(resp)
        {
            latest = Some(s);
        } else if let Some(s) = extract_openai_usage(&ev) {
            latest = Some(s);
        }
    }

    latest
}

fn extract_openai_usage(root: &Value) -> Option<ApiUsageSample> {
    let usage = root.get("usage")?;
    let input = usage
        .get("input_tokens")
        .or_else(|| usage.get("prompt_tokens"))
        .and_then(Value::as_u64)?;

    let cached = usage
        .get("input_tokens_details")
        .and_then(|d| d.get("cached_tokens"))
        .or_else(|| {
            usage
                .get("prompt_tokens_details")
                .and_then(|d| d.get("cached_tokens"))
        })
        .or_else(|| usage.get("prompt_cache_hit_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0);

    let output = usage
        .get("output_tokens")
        .or_else(|| usage.get("completion_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0);

    Some(ApiUsageSample {
        input_tokens: input.saturating_sub(cached),
        cache_read_tokens: cached,
        cache_creation_tokens: 0,
        output_tokens: output,
        model: root.get("model").and_then(Value::as_str).map(String::from),
    })
}
