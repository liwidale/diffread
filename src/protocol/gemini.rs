use crate::engine::tool_parse::{FileReadTarget, ToolCallKind, classify_tool_call};
use crate::ledger::{FileReadInput, SessionLedger, hash_json_value};
use crate::telemetry::ApiUsageSample;
use serde_json::Value;
use std::collections::{HashMap, HashSet, VecDeque};

pub fn transform_generate(
    payload: &mut Value,
    agent: &str,
    ledger: &SessionLedger,
) -> (Option<String>, bool) {
    let sys = payload
        .get("systemInstruction")
        .or_else(|| payload.get("system_instruction"))
        .map(extract_parts_text)
        .unwrap_or_default();
    let first_content = payload
        .get("contents")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .map(extract_parts_text)
        .unwrap_or_default();

    let session_id = SessionLedger::derive_session_id("gemini", &[&sys, &first_content]);

    let Some(contents) = payload.get("contents").and_then(Value::as_array) else {
        return (Some(session_id), false);
    };

    let mut pending_by_name: HashMap<String, VecDeque<(String, FileReadTarget)>> = HashMap::new();
    let mut by_id: HashMap<String, FileReadTarget> = HashMap::new();
    let mut mutated_paths: HashSet<String> = HashSet::new();
    let mut active_call_ids: HashSet<String> = HashSet::new();
    let mut reads: Vec<FileReadInput> = Vec::new();
    let mut response_slots: Vec<(usize, usize, String, Option<String>)> = Vec::new();
    let mut seq = 0usize;

    for (c_idx, content) in contents.iter().enumerate() {
        let Some(parts) = content.get("parts").and_then(Value::as_array) else {
            continue;
        };
        for (p_idx, part) in parts.iter().enumerate() {
            if let Some(fc) = part.get("functionCall") {
                seq += 1;
                let name = fc.get("name").and_then(Value::as_str).unwrap_or_default();
                let args = fc.get("args").unwrap_or(&Value::Null);
                let call_id = fc
                    .get("id")
                    .and_then(Value::as_str)
                    .map(String::from)
                    .unwrap_or_else(|| format!("gemini-{name}-{seq}"));
                match classify_tool_call(name, args) {
                    ToolCallKind::FileRead(target) => {
                        by_id.insert(call_id.clone(), target.clone());
                        pending_by_name
                            .entry(name.to_string())
                            .or_default()
                            .push_back((call_id, target));
                    }
                    ToolCallKind::FileMutation(m) => {
                        mutated_paths.insert(m.path);
                    }
                    ToolCallKind::Other => {}
                }
            } else if let Some(fr) = part.get("functionResponse") {
                let name = fr.get("name").and_then(Value::as_str).unwrap_or_default();
                let resolved = fr
                    .get("id")
                    .and_then(Value::as_str)
                    .and_then(|id| by_id.get(id).map(|t| (id.to_string(), t.clone())))
                    .or_else(|| pending_by_name.get_mut(name).and_then(VecDeque::pop_front));

                let Some((call_id, target)) = resolved else {
                    continue;
                };
                active_call_ids.insert(call_id.clone());
                if let Some((field_key, raw_text)) = extract_response_text(fr.get("response")) {
                    reads.push(FileReadInput {
                        call_id: call_id.clone(),
                        path: target.path,
                        source_tool: target.source_tool,
                        offset: target.offset,
                        raw_content: raw_text,
                    });
                    response_slots.push((c_idx, p_idx, call_id, field_key));
                }
            }
        }
    }

    let outcome = ledger.process_reads(
        &session_id,
        agent,
        "gemini",
        &active_call_ids,
        &mutated_paths,
        &reads,
    );

    let mut modified = false;
    if !outcome.replacements.is_empty()
        && let Some(contents_mut) = payload.get_mut("contents").and_then(Value::as_array_mut)
    {
        for (c_idx, p_idx, call_id, field_key) in response_slots {
            let Some(replacement) = outcome.replacements.get(&call_id) else {
                continue;
            };
            if let Some(resp) = contents_mut
                .get_mut(c_idx)
                .and_then(|c| c.get_mut("parts"))
                .and_then(Value::as_array_mut)
                .and_then(|p| p.get_mut(p_idx))
                .and_then(|p| p.get_mut("functionResponse"))
                .and_then(|fr| fr.get_mut("response"))
            {
                match (resp, field_key) {
                    (Value::String(s), None) => {
                        *s = replacement.clone();
                        modified = true;
                    }
                    (Value::Object(map), Some(key)) => {
                        map.insert(key, Value::String(replacement.clone()));
                        modified = true;
                    }
                    _ => {}
                }
            }
        }
    }

    if let Some(contents_after) = payload.get("contents").and_then(Value::as_array) {
        let hashes: Vec<String> = contents_after.iter().map(hash_json_value).collect();
        ledger.verify_prefix_integrity(&session_id, &hashes);
    }

    (Some(session_id), modified)
}

fn extract_parts_text(obj: &Value) -> String {
    obj.get("parts")
        .and_then(Value::as_array)
        .map(|parts| {
            parts
                .iter()
                .filter_map(|p| p.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

fn extract_response_text(resp: Option<&Value>) -> Option<(Option<String>, String)> {
    match resp {
        Some(Value::String(s)) => Some((None, s.clone())),
        Some(Value::Object(map)) => {
            for key in ["content", "output", "result", "text", "file_content"] {
                if let Some(Value::String(s)) = map.get(key) {
                    return Some((Some(key.to_string()), s.clone()));
                }
            }
            None
        }
        _ => None,
    }
}

pub fn parse_usage(bytes: &[u8]) -> Option<ApiUsageSample> {
    if let Ok(json) = serde_json::from_slice::<Value>(bytes)
        && let Some(sample) = extract_gemini_usage(&json)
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
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(ev) = serde_json::from_str::<Value>(trimmed)
            && let Some(s) = extract_gemini_usage(&ev)
        {
            latest = Some(s);
        }
    }
    latest
}

fn extract_gemini_usage(root: &Value) -> Option<ApiUsageSample> {
    let meta = root.get("usageMetadata")?;
    let prompt = meta.get("promptTokenCount").and_then(Value::as_u64)?;
    let cached = meta
        .get("cachedContentTokenCount")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let output = meta
        .get("candidatesTokenCount")
        .and_then(Value::as_u64)
        .unwrap_or(0);

    Some(ApiUsageSample {
        input_tokens: prompt.saturating_sub(cached),
        cache_read_tokens: cached,
        cache_creation_tokens: 0,
        output_tokens: output,
        model: root
            .get("modelVersion")
            .and_then(Value::as_str)
            .map(String::from),
    })
}
