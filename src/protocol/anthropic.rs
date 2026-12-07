use crate::engine::tool_parse::{FileReadTarget, ToolCallKind, classify_tool_call};
use crate::ledger::{FileReadInput, SessionLedger, hash_json_value};
use crate::telemetry::ApiUsageSample;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub fn transform_messages(
    payload: &mut Value,
    agent: &str,
    ledger: &SessionLedger,
) -> (Option<String>, bool) {
    let system_fp = extract_system_fingerprint(payload.get("system"));
    let first_user_fp = payload
        .get("messages")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .map(extract_message_text)
        .unwrap_or_default();

    let session_id = SessionLedger::derive_session_id("anthropic", &[&system_fp, &first_user_fp]);

    let Some(messages) = payload.get("messages").and_then(Value::as_array) else {
        return (Some(session_id), false);
    };

    let mut read_targets: HashMap<String, FileReadTarget> = HashMap::new();
    let mut mutated_paths: HashSet<String> = HashSet::new();
    let mut active_call_ids: HashSet<String> = HashSet::new();
    let mut reads: Vec<FileReadInput> = Vec::new();

    for msg in messages {
        let Some(blocks) = msg.get("content").and_then(Value::as_array) else {
            continue;
        };
        for block in blocks {
            let block_type = block
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if block_type == "tool_use" {
                let Some(id) = block.get("id").and_then(Value::as_str) else {
                    continue;
                };
                let name = block
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let input = block.get("input").unwrap_or(&Value::Null);
                match classify_tool_call(name, input) {
                    ToolCallKind::FileRead(target) => {
                        read_targets.insert(id.to_string(), target);
                    }
                    ToolCallKind::FileMutation(mut_target) => {
                        mutated_paths.insert(mut_target.path);
                    }
                    ToolCallKind::Other => {}
                }
            } else if block_type == "tool_result" {
                let Some(tool_use_id) = block.get("tool_use_id").and_then(Value::as_str) else {
                    continue;
                };
                active_call_ids.insert(tool_use_id.to_string());
                if block.get("is_error").and_then(Value::as_bool) == Some(true) {
                    continue;
                }
                if let Some(target) = read_targets.get(tool_use_id)
                    && let Some(raw_text) = extract_tool_result_text(block.get("content"))
                {
                    reads.push(FileReadInput {
                        call_id: tool_use_id.to_string(),
                        path: target.path.clone(),
                        source_tool: target.source_tool.clone(),
                        offset: target.offset,
                        raw_content: raw_text,
                    });
                }
            }
        }
    }

    let outcome = ledger.process_reads(
        &session_id,
        agent,
        "anthropic",
        &active_call_ids,
        &mutated_paths,
        &reads,
    );

    let mut modified = false;
    if !outcome.replacements.is_empty()
        && let Some(messages_mut) = payload.get_mut("messages").and_then(Value::as_array_mut)
    {
        for msg in messages_mut.iter_mut() {
            let Some(blocks) = msg.get_mut("content").and_then(Value::as_array_mut) else {
                continue;
            };
            for block in blocks.iter_mut() {
                if block.get("type").and_then(Value::as_str) != Some("tool_result") {
                    continue;
                }
                let Some(id) = block
                    .get("tool_use_id")
                    .and_then(Value::as_str)
                    .map(String::from)
                else {
                    continue;
                };
                if let Some(replacement) = outcome.replacements.get(&id) {
                    apply_tool_result_replacement(block, replacement);
                    modified = true;
                }
            }
        }
    }

    if let Some(messages_after) = payload.get("messages").and_then(Value::as_array) {
        let hashes: Vec<String> = messages_after.iter().map(hash_json_value).collect();
        ledger.verify_prefix_integrity(&session_id, &hashes);
    }

    (Some(session_id), modified)
}

fn extract_system_fingerprint(sys: Option<&Value>) -> String {
    match sys {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(|item| item.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

fn extract_message_text(msg: &Value) -> String {
    match msg.get("content") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(|b| b.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

fn extract_tool_result_text(content: Option<&Value>) -> Option<String> {
    match content {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Array(blocks)) => {
            let mut has_non_text = false;
            let mut texts = Vec::new();
            for b in blocks {
                match b.get("type").and_then(Value::as_str) {
                    Some("text") => {
                        if let Some(t) = b.get("text").and_then(Value::as_str) {
                            texts.push(t);
                        }
                    }
                    _ => has_non_text = true,
                }
            }
            if has_non_text || texts.is_empty() {
                None
            } else {
                Some(texts.join("\n"))
            }
        }
        _ => None,
    }
}

fn apply_tool_result_replacement(block: &mut Value, replacement: &str) {
    match block.get_mut("content") {
        Some(Value::String(s)) => {
            *s = replacement.to_string();
        }
        Some(Value::Array(arr)) => {
            // Preserve cache_control on the first text block if present.
            let cache_ctrl = arr.first().and_then(|b| b.get("cache_control")).cloned();
            let mut new_block = serde_json::json!({
                "type": "text",
                "text": replacement,
            });
            if let Some(cc) = cache_ctrl
                && let Some(obj) = new_block.as_object_mut()
            {
                obj.insert("cache_control".into(), cc);
            }
            *arr = vec![new_block];
        }
        _ => {}
    }
}

pub fn parse_usage(bytes: &[u8]) -> Option<ApiUsageSample> {
    if let Ok(json) = serde_json::from_slice::<Value>(bytes)
        && let Some(sample) = extract_usage_json(&json)
    {
        return Some(sample);
    }

    let text = std::str::from_utf8(bytes).ok()?;
    let mut sample = ApiUsageSample::default();
    let mut found = false;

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
        let ev_type = ev.get("type").and_then(Value::as_str).unwrap_or_default();
        if ev_type == "message_start"
            && let Some(msg) = ev.get("message")
        {
            if let Some(m) = msg.get("model").and_then(Value::as_str) {
                sample.model = Some(m.to_string());
            }
            if let Some(u) = msg.get("usage") {
                merge_anthropic_usage(&mut sample, u);
                found = true;
            }
        } else if ev_type == "message_delta"
            && let Some(u) = ev.get("usage")
        {
            merge_anthropic_usage(&mut sample, u);
            found = true;
        }
    }

    if found { Some(sample) } else { None }
}

fn extract_usage_json(json: &Value) -> Option<ApiUsageSample> {
    let usage = json.get("usage")?;
    let mut sample = ApiUsageSample {
        model: json.get("model").and_then(Value::as_str).map(String::from),
        ..Default::default()
    };
    merge_anthropic_usage(&mut sample, usage);
    Some(sample)
}

fn merge_anthropic_usage(sample: &mut ApiUsageSample, usage: &Value) {
    if let Some(v) = usage.get("input_tokens").and_then(Value::as_u64) {
        sample.input_tokens = sample.input_tokens.max(v);
    }
    if let Some(v) = usage.get("cache_read_input_tokens").and_then(Value::as_u64) {
        sample.cache_read_tokens = sample.cache_read_tokens.max(v);
    }
    if let Some(v) = usage
        .get("cache_creation_input_tokens")
        .and_then(Value::as_u64)
    {
        sample.cache_creation_tokens = sample.cache_creation_tokens.max(v);
    }
    if let Some(v) = usage.get("output_tokens").and_then(Value::as_u64) {
        sample.output_tokens = sample.output_tokens.max(v);
    }
}
