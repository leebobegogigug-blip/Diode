use crate::ws::AppState;
use axum::{
    extract::{Query, State},
    http::{HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use std::collections::HashMap;
use std::sync::Arc;

pub const INDEX_HTML: &[u8] = include_bytes!("../web/dist/index.html");
pub const APP_JS: &[u8] = include_bytes!("../web/dist/app.js");
pub const APP_CSS: &[u8] = include_bytes!("../web/dist/app.css");

fn forbidden(state: &AppState, msg: &str) -> Response {
    let mut hdrs = state.auth.security_headers(false);
    hdrs.insert(
        "content-type",
        HeaderValue::from_static("application/json; charset=utf-8"),
    );
    let body = format!(r#"{{"ok":false,"error":"{msg}"}}"#);
    (StatusCode::FORBIDDEN, hdrs, body).into_response()
}

fn serve_bytes(
    state: &AppState,
    headers: &HeaderMap,
    params: &HashMap<String, String>,
    content_type: &'static str,
    bytes: &'static [u8],
) -> Response {
    let q_tok = params.get("token").map(String::as_str);
    let set_cookie = match state.auth.verify_http(headers, q_tok) {
        Ok(sc) => sc,
        Err(msg) => return forbidden(state, msg),
    };
    let mut hdrs = state.auth.security_headers(set_cookie);
    hdrs.insert("content-type", HeaderValue::from_static(content_type));
    (StatusCode::OK, hdrs, bytes).into_response()
}

pub async fn get_index(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    serve_bytes(
        &state,
        &headers,
        &params,
        "text/html; charset=utf-8",
        INDEX_HTML,
    )
}

pub async fn get_app_js(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    serve_bytes(
        &state,
        &headers,
        &params,
        "application/javascript; charset=utf-8",
        APP_JS,
    )
}

pub async fn get_app_css(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    serve_bytes(&state, &headers, &params, "text/css; charset=utf-8", APP_CSS)
}

pub async fn get_healthz(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let q_tok = params.get("token").map(String::as_str);
    let set_cookie = match state.auth.verify_http(&headers, q_tok) {
        Ok(sc) => sc,
        Err(msg) => return forbidden(&state, msg),
    };
    if let Some(ms) = params.get("hold").and_then(|s| s.parse::<u64>().ok()) {
        tokio::time::sleep(std::time::Duration::from_millis(ms.min(1500))).await;
    }
    let mut hdrs = state.auth.security_headers(set_cookie);
    hdrs.insert(
        "content-type",
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    (StatusCode::OK, hdrs, "diode-mux:ok").into_response()
}

pub async fn post_shutdown(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let q_tok = params.get("token").map(String::as_str);
    if let Err(msg) = state.auth.verify_http(&headers, q_tok) {
        return forbidden(&state, msg);
    }
    state.shutdown.notify_waiters();
    let hdrs = state.auth.security_headers(false);
    (StatusCode::OK, hdrs, r#"{"ok":true}"#).into_response()
}
