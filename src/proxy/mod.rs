use crate::config::Config;
use crate::ledger::SessionLedger;
use crate::protocol::{extract_usage_from_response, resolve_route, transform_request};
use crate::telemetry::ReadEvent;
use axum::Router;
use axum::body::Body;
use axum::extract::{Path as AxumPath, State};
use axum::http::{HeaderName, HeaderValue, Method, Request, Response, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{Html, IntoResponse, Json};
use axum::routing::{get, post};
use bytes::Bytes;
use futures_util::StreamExt;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio_stream::wrappers::{BroadcastStream, ReceiverStream};
use tower_http::cors::CorsLayer;

const INSPECTOR_HTML: &str = include_str!("../ui/index.html");

#[derive(Clone)]
pub struct ProxyState {
    pub config: Config,
    pub ledger: Arc<SessionLedger>,
    pub client: reqwest::Client,
}

impl ProxyState {
    pub fn new(config: Config, ledger: Arc<SessionLedger>) -> Result<Self, String> {
        let client = reqwest::Client::builder()
            .pool_max_idle_per_host(16)
            .build()
            .map_err(|e| format!("failed to build HTTP client: {e}"))?;
        Ok(Self {
            config,
            ledger,
            client,
        })
    }
}

pub fn build_router(state: ProxyState) -> Router {
    Router::new()
        .route("/_diffread", get(inspector_page))
        .route("/_diffread/", get(inspector_page))
        .route("/_diffread/icons/{name}", get(agent_icon_handler))
        .route("/_diffread/health", get(health_handler))
        .route("/_diffread/api/state", get(state_handler))
        .route("/_diffread/api/events", get(events_sse_handler))
        .route("/_diffread/api/hook-event", post(hook_event_handler))
        .route("/_diffread/api/pause", post(pause_handler))
        .route("/_diffread/api/demo", post(demo_handler))
        .route("/_diffread/api/reset", post(reset_handler))
        .fallback(proxy_handler)
        .layer(CorsLayer::permissive())
        .with_state(state)
}

pub async fn bind_listener(bind: &str, port: u16) -> Result<(TcpListener, SocketAddr), String> {
    let addr = format!("{bind}:{port}");
    let listener = TcpListener::bind(&addr)
        .await
        .map_err(|e| format!("could not bind {addr}: {e}"))?;
    let local = listener
        .local_addr()
        .map_err(|e| format!("could not read local address: {e}"))?;
    Ok((listener, local))
}

pub async fn serve(listener: TcpListener, state: ProxyState) -> Result<(), String> {
    let app = build_router(state);
    axum::serve(listener, app)
        .await
        .map_err(|e| format!("proxy server error: {e}"))
}

async fn inspector_page() -> Html<&'static str> {
    Html(INSPECTOR_HTML)
}

async fn agent_icon_handler(AxumPath(name): AxumPath<String>) -> Response<Body> {
    let key = name
        .trim_end_matches(".png")
        .trim_end_matches(".jpg")
        .to_ascii_lowercase();

    let asset: Option<(&'static [u8], &'static str)> = match key.as_str() {
        "claude-code" | "claude" | "anthropic" => Some((
            include_bytes!("../../.github/assets/agents/claude-code.png"),
            "image/png",
        )),
        "opencode" => Some((
            include_bytes!("../../.github/assets/agents/opencode.png"),
            "image/png",
        )),
        "codex" | "openai" => Some((
            include_bytes!("../../.github/assets/agents/codex.png"),
            "image/png",
        )),
        "antigravity" | "gemini" => Some((
            include_bytes!("../../.github/assets/agents/antigravity.png"),
            "image/png",
        )),
        "github-copilot" | "copilot" => Some((
            include_bytes!("../../.github/assets/agents/github-copilot.png"),
            "image/png",
        )),
        "factory-droid" | "droid" => Some((
            include_bytes!("../../.github/assets/agents/factory-droid.png"),
            "image/png",
        )),
        "pi" => Some((
            include_bytes!("../../.github/assets/agents/pi.jpg"),
            "image/jpeg",
        )),
        "oh-my-pi" | "omp" => Some((
            include_bytes!("../../.github/assets/agents/oh-my-pi.png"),
            "image/png",
        )),
        "cline" => Some((
            include_bytes!("../../.github/assets/agents/cline.png"),
            "image/png",
        )),
        "cursor" => Some((
            include_bytes!("../../.github/assets/agents/cursor.png"),
            "image/png",
        )),
        "grok-build" | "grok" | "xai" => Some((
            include_bytes!("../../.github/assets/agents/grok-build.png"),
            "image/png",
        )),
        "kilo-code" | "kilocode" => Some((
            include_bytes!("../../.github/assets/agents/kilo-code.png"),
            "image/png",
        )),
        "amp" => Some((
            include_bytes!("../../.github/assets/agents/amp.png"),
            "image/png",
        )),
        "kimi-code" | "kimi" | "moonshot" => Some((
            include_bytes!("../../.github/assets/agents/kimi-code.jpg"),
            "image/jpeg",
        )),
        "zcode" | "zai" => Some((
            include_bytes!("../../.github/assets/agents/zcode.png"),
            "image/png",
        )),
        "deepseek" => Some((
            include_bytes!("../../.github/assets/agents/deepseek.png"),
            "image/png",
        )),
        _ => None,
    };

    match asset {
        Some((bytes, mime)) => Response::builder()
            .status(StatusCode::OK)
            .header("content-type", mime)
            .header("cache-control", "public, max-age=86400")
            .body(Body::from(bytes))
            .unwrap_or_else(|_| Response::new(Body::empty())),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::empty())
            .unwrap_or_else(|_| Response::new(Body::empty())),
    }
}

async fn health_handler() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok",
        "service": "diffread",
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

async fn state_handler(State(state): State<ProxyState>) -> impl IntoResponse {
    Json(state.ledger.snapshot())
}

async fn events_sse_handler(
    State(state): State<ProxyState>,
) -> Sse<impl futures_util::Stream<Item = Result<Event, Infallible>>> {
    let rx = state.ledger.subscribe();
    let stream = BroadcastStream::new(rx).filter_map(|item| async move {
        match item {
            Ok(ev) => {
                let data = serde_json::to_string(&ev).ok()?;
                Some(Ok(Event::default().event("read").data(data)))
            }
            Err(_) => None,
        }
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

async fn hook_event_handler(
    State(state): State<ProxyState>,
    Json(event): Json<ReadEvent>,
) -> StatusCode {
    state.ledger.record_external_hook_event(event);
    StatusCode::ACCEPTED
}

async fn reset_handler(State(state): State<ProxyState>) -> StatusCode {
    state.ledger.reset();
    StatusCode::NO_CONTENT
}

#[derive(serde::Deserialize, Default)]
struct PausePayload {
    paused: Option<bool>,
}

async fn pause_handler(
    State(state): State<ProxyState>,
    body: Option<Json<PausePayload>>,
) -> Json<serde_json::Value> {
    let next = match body.and_then(|Json(p)| p.paused) {
        Some(v) => v,
        None => !state.ledger.is_paused(),
    };
    state.ledger.set_paused(next);
    Json(serde_json::json!({ "paused": next }))
}

async fn demo_handler(State(state): State<ProxyState>) -> impl IntoResponse {
    match crate::replay::run_demo_into_ledger(&state.ledger) {
        Ok(report) => (StatusCode::OK, Json(serde_json::json!(report))).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e })),
        )
            .into_response(),
    }
}

async fn proxy_handler(State(state): State<ProxyState>, req: Request<Body>) -> Response<Body> {
    let method = req.method().clone();
    let uri = req.uri().clone();
    let headers = req.headers().clone();

    let route = resolve_route(uri.path(), uri.query(), &headers, &state.config);
    let target_url = format!("{}{}", route.upstream_base, route.upstream_path);

    let body_bytes = match axum::body::to_bytes(req.into_body(), 128 * 1024 * 1024).await {
        Ok(b) => b,
        Err(e) => {
            return error_response(
                StatusCode::BAD_REQUEST,
                &format!("failed to read request body: {e}"),
            );
        }
    };

    let transformed = if method == Method::POST {
        transform_request(route.protocol, &route.agent, &body_bytes, &state.ledger)
    } else {
        crate::protocol::TransformedRequest {
            body: body_bytes.to_vec(),
            session_id: None,
            modified: false,
        }
    };

    let mut upstream_req = state.client.request(method, &target_url);
    for (name, value) in &headers {
        if should_skip_request_header(name) {
            continue;
        }
        upstream_req = upstream_req.header(name, value);
    }

    if !transformed.body.is_empty() {
        upstream_req = upstream_req.body(transformed.body);
    }

    let upstream_resp = match upstream_req.send().await {
        Ok(r) => r,
        Err(e) => {
            return error_response(
                StatusCode::BAD_GATEWAY,
                &format!("upstream request to {target_url} failed: {e}"),
            );
        }
    };

    let status = upstream_resp.status();
    let resp_headers = upstream_resp.headers().clone();
    let mut response_builder = Response::builder().status(status);
    if let Some(map) = response_builder.headers_mut() {
        for (name, value) in &resp_headers {
            if should_skip_response_header(name) {
                continue;
            }
            map.append(name, value.clone());
        }
        if transformed.modified {
            let _ = map.insert(
                HeaderName::from_static("x-diffread-active"),
                HeaderValue::from_static("1"),
            );
        }
    }

    let (tx, rx) = mpsc::channel::<Result<Bytes, std::io::Error>>(32);
    let ledger = Arc::clone(&state.ledger);
    let session_id = transformed.session_id;
    let protocol = route.protocol;
    let mut byte_stream = upstream_resp.bytes_stream();

    tokio::spawn(async move {
        // Keep a bounded tail buffer for SSE usage extraction without blocking chunk delivery.
        let mut usage_buf: Vec<u8> = Vec::new();
        const MAX_CAPTURE: usize = 512 * 1024;

        while let Some(chunk_res) = byte_stream.next().await {
            match chunk_res {
                Ok(chunk) => {
                    if session_id.is_some() {
                        if usage_buf.len() + chunk.len() <= MAX_CAPTURE {
                            usage_buf.extend_from_slice(&chunk);
                        } else if chunk.len() < MAX_CAPTURE {
                            let drop_len = (usage_buf.len() + chunk.len()) - MAX_CAPTURE;
                            usage_buf.drain(..drop_len);
                            usage_buf.extend_from_slice(&chunk);
                        }
                    }
                    if tx.send(Ok(chunk)).await.is_err() {
                        break;
                    }
                }
                Err(e) => {
                    let _ = tx.send(Err(std::io::Error::other(e.to_string()))).await;
                    break;
                }
            }
        }

        if let Some(sid) = session_id
            && !usage_buf.is_empty()
            && let Some(usage) = extract_usage_from_response(protocol, &usage_buf)
        {
            ledger.record_api_usage(&sid, usage);
        }
    });

    let stream = ReceiverStream::new(rx);
    response_builder
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| {
            error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "failed to construct proxy response",
            )
        })
}

fn should_skip_request_header(name: &HeaderName) -> bool {
    matches!(
        name.as_str(),
        "host"
            | "content-length"
            | "connection"
            | "transfer-encoding"
            | "keep-alive"
            | "proxy-connection"
            | "upgrade"
            | "x-diffread-upstream"
            | "x-diffread-agent"
    )
}

fn should_skip_response_header(name: &HeaderName) -> bool {
    matches!(
        name.as_str(),
        "transfer-encoding" | "connection" | "keep-alive" | "content-length"
    )
}

fn error_response(status: StatusCode, msg: &str) -> Response<Body> {
    let payload = serde_json::json!({
        "error": {
            "type": "diffread_proxy_error",
            "message": msg,
        }
    });
    Response::builder()
        .status(status)
        .header("content-type", "application/json")
        .body(Body::from(payload.to_string()))
        .unwrap_or_else(|_| Response::new(Body::empty()))
}
