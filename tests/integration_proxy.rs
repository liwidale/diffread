use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use diffread::config::Config;
use diffread::ledger::SessionLedger;
use diffread::proxy::{ProxyState, bind_listener, serve};
use diffread::telemetry::DashboardSnapshot;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
struct MockUpstreamState {
    captured: Arc<Mutex<Vec<Value>>>,
}

fn make_source_file(edit: Option<(usize, &str)>) -> String {
    let mut lines = Vec::new();
    for i in 1..=100 {
        if let Some((idx, txt)) = edit
            && i == idx
        {
            lines.push(format!("{i:>5}\u{2192}{txt}"));
        } else {
            lines.push(format!(
                "{i:>5}\u{2192}export const row_{i} = computeRow({i}, \"payload-{i}\");"
            ));
        }
    }
    lines.join("\n")
}

async fn mock_anthropic(State(state): State<MockUpstreamState>, body: Bytes) -> Response {
    let val: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    state.captured.lock().unwrap().push(val);

    let sse = concat!(
        "event: message_start\n",
        "data: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_1\",\"model\":\"claude-sonnet-4-6\",\"usage\":{\"input_tokens\":420,\"cache_creation_input_tokens\":120,\"cache_read_input_tokens\":18400}}}\n\n",
        "event: message_delta\n",
        "data: {\"type\":\"message_delta\",\"usage\":{\"output_tokens\":95}}\n\n",
        "event: message_stop\n",
        "data: {\"type\":\"message_stop\"}\n\n"
    );

    Response::builder()
        .status(200)
        .header("content-type", "text/event-stream")
        .body(axum::body::Body::from(sse))
        .unwrap()
}

async fn mock_openai_responses(
    State(state): State<MockUpstreamState>,
    body: Bytes,
) -> impl IntoResponse {
    let val: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    state.captured.lock().unwrap().push(val);

    axum::Json(json!({
        "id": "resp_1",
        "model": "gpt-5-codex",
        "usage": {
            "input_tokens": 5000,
            "input_tokens_details": { "cached_tokens": 4600 },
            "output_tokens": 80
        }
    }))
}

async fn mock_deepseek_chat(
    State(state): State<MockUpstreamState>,
    body: Bytes,
) -> impl IntoResponse {
    let val: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    state.captured.lock().unwrap().push(val);

    axum::Json(json!({
        "id": "chat_1",
        "model": "deepseek-reasoner",
        "usage": {
            "prompt_tokens": 4000,
            "prompt_cache_hit_tokens": 3700,
            "completion_tokens": 60
        }
    }))
}

async fn mock_gemini(State(state): State<MockUpstreamState>, body: Bytes) -> impl IntoResponse {
    let val: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    state.captured.lock().unwrap().push(val);

    axum::Json(json!({
        "modelVersion": "gemini-2.5-pro",
        "usageMetadata": {
            "promptTokenCount": 6000,
            "cachedContentTokenCount": 5400,
            "candidatesTokenCount": 70
        }
    }))
}

async fn start_test_stack() -> (String, MockUpstreamState) {
    let mock_state = MockUpstreamState::default();
    let mock_app = Router::new()
        .route("/v1/messages", post(mock_anthropic))
        .route("/v1/responses", post(mock_openai_responses))
        .route("/v1/chat/completions", post(mock_deepseek_chat))
        .route(
            "/v1beta/models/gemini-2.5-pro:generateContent",
            post(mock_gemini),
        )
        .with_state(mock_state.clone());

    let (mock_listener, mock_addr) = bind_listener("127.0.0.1", 0).await.unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(mock_listener, mock_app).await;
    });

    let mock_url = format!("http://{mock_addr}");
    let mut cfg = Config {
        port: 0,
        loop_breaker_turns: 0,
        ..Config::default()
    };
    for key in ["anthropic", "openai", "deepseek", "gemini"] {
        cfg.upstreams.insert(key.into(), mock_url.clone());
    }

    let ledger = SessionLedger::new(cfg.clone());
    let proxy_state = ProxyState::new(cfg.clone(), ledger).unwrap();
    let (proxy_listener, proxy_addr) = bind_listener("127.0.0.1", 0).await.unwrap();
    tokio::spawn(async move {
        let _ = serve(proxy_listener, proxy_state).await;
    });

    (format!("http://{proxy_addr}"), mock_state)
}

#[tokio::test]
async fn end_to_end_anthropic_kv_prefix_and_compaction() {
    let (proxy_url, mock) = start_test_stack().await;
    let client = reqwest::Client::new();

    let v1 = make_source_file(None);
    let v2 = make_source_file(Some((
        40,
        "export const row_40 = computeRowRefactored(40);",
    )));

    // Turn 1: baseline read
    let mut messages = vec![
        json!({"role": "user", "content": "Refactor src/grid.ts"}),
        json!({"role": "assistant", "content": [{"type": "tool_use", "id": "tu_1", "name": "Read", "input": {"file_path": "src/grid.ts"}}]}),
        json!({"role": "user", "content": [{"type": "tool_result", "tool_use_id": "tu_1", "content": v1}]}),
    ];
    let r1 = client
        .post(format!("{proxy_url}/anthropic/v1/messages"))
        .json(&json!({"model": "claude-sonnet-4-6", "system": "sys-a", "messages": messages}))
        .send()
        .await
        .unwrap();
    assert_eq!(r1.status(), 200);
    let _ = r1.bytes().await.unwrap();

    // Turn 2: re-read after 1-line edit -> unified diff
    messages.push(json!({"role": "assistant", "content": [{"type": "tool_use", "id": "tu_2", "name": "Read", "input": {"file_path": "src/grid.ts"}}]}));
    messages.push(json!({"role": "user", "content": [{"type": "tool_result", "tool_use_id": "tu_2", "content": v2}]}));
    let r2 = client
        .post(format!("{proxy_url}/anthropic/v1/messages"))
        .json(&json!({"model": "claude-sonnet-4-6", "system": "sys-a", "messages": messages}))
        .send()
        .await
        .unwrap();
    assert_eq!(r2.status(), 200);
    assert_eq!(r2.headers().get("x-diffread-active").unwrap(), "1");
    let _ = r2.bytes().await.unwrap();

    // Turn 3: replay history + unchanged re-read -> frozen turn 2 must remain byte-identical
    messages.push(json!({"role": "assistant", "content": [{"type": "tool_use", "id": "tu_3", "name": "Read", "input": {"file_path": "src/grid.ts"}}]}));
    messages.push(json!({"role": "user", "content": [{"type": "tool_result", "tool_use_id": "tu_3", "content": v1}]}));
    let r3 = client
        .post(format!("{proxy_url}/anthropic/v1/messages"))
        .json(&json!({"model": "claude-sonnet-4-6", "system": "sys-a", "messages": messages}))
        .send()
        .await
        .unwrap();
    assert_eq!(r3.status(), 200);
    let _ = r3.bytes().await.unwrap();

    // Subagent with different first user prompt must get full file, not stub
    let sub_msgs = vec![
        json!({"role": "user", "content": "Subagent task: inspect src/grid.ts"}),
        json!({"role": "assistant", "content": [{"type": "tool_use", "id": "sub_1", "name": "Read", "input": {"file_path": "src/grid.ts"}}]}),
        json!({"role": "user", "content": [{"type": "tool_result", "tool_use_id": "sub_1", "content": v1}]}),
    ];
    let r_sub = client
        .post(format!("{proxy_url}/anthropic/v1/messages"))
        .json(
            &json!({"model": "claude-sonnet-4-6", "system": "subagent-sys", "messages": sub_msgs}),
        )
        .send()
        .await
        .unwrap();
    assert!(r_sub.headers().get("x-diffread-active").is_none());
    let _ = r_sub.bytes().await.unwrap();

    // Verify captured upstream payloads
    let captured = mock.captured.lock().unwrap().clone();
    assert_eq!(captured.len(), 4);

    let t2_msgs = captured[1]["messages"].as_array().unwrap();
    let t3_msgs = captured[2]["messages"].as_array().unwrap();
    // Strict KV-cache prefix invariant: every message in turn 2 equals turn 3 prefix byte-for-byte.
    assert_eq!(&t2_msgs[..], &t3_msgs[..t2_msgs.len()]);

    let t2_content = t2_msgs[4]["content"][0]["content"].as_str().unwrap();
    assert!(t2_content.starts_with("[DiffRead: unified diff]"));

    let t3_content = t3_msgs[6]["content"][0]["content"].as_str().unwrap();
    assert!(t3_content.starts_with("[DiffRead: unchanged]"));

    let sub_content = captured[3]["messages"][2]["content"][0]["content"]
        .as_str()
        .unwrap();
    assert!(!sub_content.starts_with("[DiffRead:"));

    // Allow async SSE usage tap to settle, then check inspector API
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    let snap: DashboardSnapshot = client
        .get(format!("{proxy_url}/_diffread/api/state"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();

    assert_eq!(snap.kv_prefix_breaks, 0);
    assert!(snap.diffs_served >= 1);
    assert!(snap.stubs_served >= 1);
    assert!(snap.api_cache_read_tokens >= 18400);

    let ui = client
        .get(format!("{proxy_url}/_diffread"))
        .send()
        .await
        .unwrap();
    assert_eq!(ui.status(), 200);
    assert!(
        ui.text()
            .await
            .unwrap()
            .contains("DiffRead — Live Inspector")
    );

    let icon = client
        .get(format!("{proxy_url}/_diffread/icons/claude-code"))
        .send()
        .await
        .unwrap();
    assert_eq!(icon.status(), 200);
    assert_eq!(icon.headers().get("content-type").unwrap(), "image/png");
}

#[tokio::test]
async fn end_to_end_openai_deepseek_and_gemini_protocols() {
    let (proxy_url, mock) = start_test_stack().await;
    let client = reqwest::Client::new();

    let v1 = make_source_file(None);
    let v2 = make_source_file(Some((12, "export const row_12 = updatedCodexRow(12);")));

    // 1. OpenAI Responses API (Codex)
    let mut input = vec![
        json!({"role": "user", "content": "Inspect app.ts"}),
        json!({"type": "function_call", "call_id": "call_1", "name": "read_file", "arguments": "{\"file_path\":\"src/app.ts\"}"}),
        json!({"type": "function_call_output", "call_id": "call_1", "output": v1}),
    ];
    let _ = client
        .post(format!("{proxy_url}/openai/v1/responses"))
        .json(&json!({"model": "gpt-5-codex", "instructions": "codex", "input": input}))
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();

    input.push(json!({"type": "function_call", "call_id": "call_2", "name": "read_file", "arguments": "{\"file_path\":\"src/app.ts\"}"}));
    input.push(json!({"type": "function_call_output", "call_id": "call_2", "output": v2}));
    let r_codex = client
        .post(format!("{proxy_url}/openai/v1/responses"))
        .json(&json!({"model": "gpt-5-codex", "instructions": "codex", "input": input}))
        .send()
        .await
        .unwrap();
    assert_eq!(r_codex.headers().get("x-diffread-active").unwrap(), "1");
    let _ = r_codex.bytes().await.unwrap();

    // 2. DeepSeek Chat Completions API
    let mut chat_msgs = vec![
        json!({"role": "system", "content": "deepseek-cli"}),
        json!({"role": "user", "content": "check src/lib.rs"}),
        json!({"role": "assistant", "tool_calls": [{"id": "tc_1", "type": "function", "function": {"name": "read_file", "arguments": "{\"path\":\"src/lib.rs\"}"}}]}),
        json!({"role": "tool", "tool_call_id": "tc_1", "content": v1}),
    ];
    let _ = client
        .post(format!("{proxy_url}/deepseek/v1/chat/completions"))
        .json(&json!({"model": "deepseek-reasoner", "messages": chat_msgs}))
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();

    chat_msgs.push(json!({"role": "assistant", "tool_calls": [{"id": "tc_2", "type": "function", "function": {"name": "read_file", "arguments": "{\"path\":\"src/lib.rs\"}"}}]}));
    chat_msgs.push(json!({"role": "tool", "tool_call_id": "tc_2", "content": v1}));
    let r_ds = client
        .post(format!("{proxy_url}/deepseek/v1/chat/completions"))
        .json(&json!({"model": "deepseek-reasoner", "messages": chat_msgs}))
        .send()
        .await
        .unwrap();
    assert_eq!(r_ds.headers().get("x-diffread-active").unwrap(), "1");
    let _ = r_ds.bytes().await.unwrap();

    // 3. Google Gemini API (Antigravity)
    let mut contents = vec![
        json!({"role": "user", "parts": [{"text": "Review src/main.rs"}]}),
        json!({"role": "model", "parts": [{"functionCall": {"id": "g1", "name": "view_file", "args": {"AbsolutePath": "src/main.rs"}}}]}),
        json!({"role": "user", "parts": [{"functionResponse": {"id": "g1", "name": "view_file", "response": {"content": v1}}}]}),
    ];
    let mut headers = HeaderMap::new();
    headers.insert("x-diffread-agent", "antigravity".parse().unwrap());
    let _ = client
        .post(format!(
            "{proxy_url}/gemini/v1beta/models/gemini-2.5-pro:generateContent"
        ))
        .headers(headers.clone())
        .json(&json!({"contents": contents}))
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();

    contents.push(json!({"role": "model", "parts": [{"functionCall": {"id": "g2", "name": "view_file", "args": {"AbsolutePath": "src/main.rs"}}}]}));
    contents.push(json!({"role": "user", "parts": [{"functionResponse": {"id": "g2", "name": "view_file", "response": {"content": v2}}}]}));
    let r_gem = client
        .post(format!(
            "{proxy_url}/gemini/v1beta/models/gemini-2.5-pro:generateContent"
        ))
        .headers(headers)
        .json(&json!({"contents": contents}))
        .send()
        .await
        .unwrap();
    assert_eq!(r_gem.headers().get("x-diffread-active").unwrap(), "1");
    let _ = r_gem.bytes().await.unwrap();

    let captured = mock.captured.lock().unwrap().clone();
    assert_eq!(captured.len(), 6);
    assert!(
        captured[1]["input"][4]["output"]
            .as_str()
            .unwrap()
            .starts_with("[DiffRead: unified diff]")
    );
    assert!(
        captured[3]["messages"][5]["content"]
            .as_str()
            .unwrap()
            .starts_with("[DiffRead: unchanged]")
    );
    assert!(
        captured[5]["contents"][4]["parts"][0]["functionResponse"]["response"]["content"]
            .as_str()
            .unwrap()
            .starts_with("[DiffRead: unified diff]")
    );
}

#[tokio::test]
async fn live_pause_toggle_and_demo_endpoint() {
    let (proxy_url, _mock) = start_test_stack().await;
    let client = reqwest::Client::new();

    let pause_resp: Value = client
        .post(format!("{proxy_url}/_diffread/api/pause"))
        .json(&json!({ "paused": true }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(pause_resp["paused"], true);

    let snap_paused: DashboardSnapshot = client
        .get(format!("{proxy_url}/_diffread/api/state"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(snap_paused.paused);

    let resume_resp: Value = client
        .post(format!("{proxy_url}/_diffread/api/pause"))
        .json(&json!({ "paused": false }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(resume_resp["paused"], false);

    let demo_resp = client
        .post(format!("{proxy_url}/_diffread/api/demo"))
        .send()
        .await
        .unwrap();
    assert_eq!(demo_resp.status(), 200);

    let snap_demo: DashboardSnapshot = client
        .get(format!("{proxy_url}/_diffread/api/state"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(snap_demo.total_reads, 6);
    assert_eq!(snap_demo.kv_prefix_breaks, 0);
    assert!(snap_demo.savings_percent > 65.0);
}
