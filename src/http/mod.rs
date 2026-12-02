pub mod api;
pub mod battle;
pub mod gameapi;
pub mod hotassets;
pub mod root_page;

use axum::body::Bytes;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::{json, Value};

use crate::app::App;

pub fn failed(code: &str) -> Value {
    json!({ "status": "failed", "code": code })
}

pub fn missing_info() -> Value {
    json!({ "status": "error", "msg": "Missing info" })
}

pub fn no_cache_headers(builder: axum::http::response::Builder) -> axum::http::response::Builder {
    builder
        .header(
            header::CACHE_CONTROL,
            "private, no-store, no-cache, must-revalidate, proxy-revalidate, max-age=0, s-maxage=0, no-transform",
        )
        .header(header::PRAGMA, "no-cache")
        .header(header::EXPIRES, "0")
        .header("surrogate-control", "no-store")
}

pub fn json_response(value: &Value) -> Response {
    match serde_json::to_vec(value) {
        Ok(body) => no_cache_headers(
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "application/json; charset=utf-8"),
        )
        .body(axum::body::Body::from(body))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// JSON response without the no-cache headers; the admin API instance does not
/// run the encryption plugin in the original server.
pub fn plain_json(value: &Value) -> Response {
    match serde_json::to_vec(value) {
        Ok(body) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "application/json; charset=utf-8")
            .body(axum::body::Body::from(body))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

pub fn plain_json_status(status: StatusCode, value: &Value) -> Response {
    match serde_json::to_vec(value) {
        Ok(body) => Response::builder()
            .status(status)
            .header(header::CONTENT_TYPE, "application/json; charset=utf-8")
            .body(axum::body::Body::from(body))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

pub fn json_response_status(status: StatusCode, value: &Value) -> Response {
    match serde_json::to_vec(value) {
        Ok(body) => no_cache_headers(
            Response::builder()
                .status(status)
                .header(header::CONTENT_TYPE, "application/json; charset=utf-8"),
        )
        .body(axum::body::Body::from(body))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

pub fn encrypted_json(app: &App, value: &Value) -> Response {
    let text = serde_json::to_string(value).unwrap_or_else(|_| "{}".into());
    let body = app.aes.encrypt(&text);
    no_cache_headers(
        Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "application/octet-stream"),
    )
    .body(axum::body::Body::from(body))
    .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

#[allow(dead_code)]
pub fn encrypted_json_status(app: &App, status: StatusCode, value: &Value) -> Response {
    let text = serde_json::to_string(value).unwrap_or_else(|_| "{}".into());
    let body = app.aes.encrypt(&text);
    no_cache_headers(
        Response::builder()
            .status(status)
            .header(header::CONTENT_TYPE, "application/octet-stream"),
    )
    .body(axum::body::Body::from(body))
    .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

/// Decode a request body exactly like the Node server did: encrypted routes
/// accept `application/octet-stream` (AES-128-CBC, IV first) and fall back to
/// plain JSON for other content types.
pub fn decode_body(app: &App, headers: &HeaderMap, body: &Bytes) -> Option<Value> {
    if body.is_empty() {
        return Some(Value::Null);
    }
    let is_octet = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.to_ascii_lowercase().contains("application/octet-stream"))
        .unwrap_or(false);
    let text = if is_octet {
        app.aes.decrypt(body)
    } else {
        String::from_utf8_lossy(body).to_string()
    };
    serde_json::from_str(&text).ok()
}

pub fn header_text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

pub fn html_response(html: &str) -> Response {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .body(axum::body::Body::from(html.to_string()))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

pub fn text_response(content_type: &str, text: String) -> Response {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .body(axum::body::Body::from(text))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

#[allow(dead_code)]
pub fn empty_response() -> Response {
    StatusCode::OK.into_response()
}

#[allow(dead_code)]
pub fn string_header(value: &str) -> HeaderValue {
    HeaderValue::from_str(value).unwrap_or(HeaderValue::from_static(""))
}