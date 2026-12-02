use std::sync::Arc;

use axum::body::{Body, Bytes};
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde_json::{json, Map, Value};
use tokio::io::{AsyncReadExt, AsyncSeekExt};

use crate::app::App;
use crate::http::{
    decode_body, encrypted_json, failed, header_text, no_cache_headers, text_response,
};
use crate::services::auth;

pub fn router() -> Router<Arc<App>> {
    Router::new()
        .route(
            "/server/hotassets/download_catalog/{platform}",
            get(download_catalog),
        )
        .route(
            "/server/hotassets/download_catalog_checksum/{platform}",
            get(download_catalog_checksum),
        )
        .route(
            "/server/hotassets/download_asset/{platform}/{*path}",
            get(download_asset),
        )
        .route("/server/hotassets/catalog", get(catalog))
        .route("/server/hotassets/sign", post(sign))
        .route("/server/hotassets/translation", get(translation))
        .route("/server/hotassets/songmeta", get(songmeta))
}

fn public_base(app: &App, headers: &HeaderMap) -> String {
    let configured = app.config.public_api_base.trim_end_matches('/');
    if !configured.is_empty() {
        return configured.to_string();
    }
    let host = header_text(headers, "host").unwrap_or("127.0.0.1");
    let proto = header_text(headers, "x-forwarded-proto").unwrap_or("http");
    format!("{proto}://{host}")
}

fn origin_base(app: &App) -> String {
    app.config
        .hotassets_origin
        .trim_end_matches('/')
        .to_string()
}

fn resource_url(
    app: &App,
    headers: &HeaderMap,
    platform: &str,
    kind: &str,
    asset_path: Option<&str>,
) -> String {
    let origin = origin_base(app);
    if !origin.is_empty() {
        return match kind {
            "asset" => format!("{origin}/assets/{platform}/{}", asset_path.unwrap_or("")),
            "catalog_checksum" => format!("{origin}/catalog/{platform}/catalog_checksum.json"),
            _ => format!("{origin}/catalog/{platform}/catalog.json"),
        };
    }
    let base = public_base(app, headers);
    match kind {
        "asset" => format!(
            "{base}/server/hotassets/download_asset/{platform}/{}",
            asset_path.unwrap_or("")
        ),
        "catalog_checksum" => format!("{base}/server/hotassets/download_catalog_checksum/{platform}"),
        _ => format!("{base}/server/hotassets/download_catalog/{platform}"),
    }
}

fn normalize_asset_path(input: &str) -> String {
    let trimmed = if let Some(rest) = input.strip_prefix('{') {
        match rest.find('}') {
            Some(end) => rest[end + 1..].trim_start_matches('/'),
            None => input,
        }
    } else {
        input
    };
    trimmed.trim_start_matches('/').to_string()
}

async fn proxy(app: &App, headers: &HeaderMap, url: &str) -> Response {
    let mut request = app
        .http
        .get(url)
        .header("Accept-Encoding", "identity");
    if let Some(range) = headers.get(header::RANGE) {
        request = request.header("Range", range);
    }

    let upstream = match request.send().await {
        Ok(response) => response,
        Err(error) => {
            let body = serde_json::to_vec(&json!({
                "status": "failed",
                "code": "HOTASSETS_ORIGIN_UNAVAILABLE",
                "message": error.to_string(),
            }))
            .unwrap_or_default();
            return no_cache_headers(
                Response::builder()
                    .status(StatusCode::BAD_GATEWAY)
                    .header(header::CONTENT_TYPE, "application/json; charset=utf-8"),
            )
            .body(Body::from(body))
            .unwrap_or_else(|_| StatusCode::BAD_GATEWAY.into_response());
        }
    };

    let status = upstream.status();
    let encoding = upstream
        .headers()
        .get(header::CONTENT_ENCODING)
        .cloned();
    let mut builder = Response::builder().status(status.as_u16());
    for name in [
        header::CONTENT_TYPE,
        header::CONTENT_LENGTH,
        header::ACCEPT_RANGES,
        header::CONTENT_RANGE,
        header::ETAG,
        header::LAST_MODIFIED,
    ] {
        if name == header::CONTENT_LENGTH && encoding.is_some() {
            continue;
        }
        if let Some(value) = upstream.headers().get(&name) {
            builder = builder.header(name, value);
        }
    }
    let stream = upstream.bytes_stream();
    no_cache_headers(builder)
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| StatusCode::BAD_GATEWAY.into_response())
}

async fn download_catalog(
    State(app): State<Arc<App>>,
    Path(platform): Path<String>,
    headers: HeaderMap,
) -> Response {
    let platform = platform.to_lowercase();
    if platform != "ios" && platform != "android" {
        return json_response_status(StatusCode::BAD_REQUEST, &failed("INVALID_PLATFORM"));
    }
    let origin = origin_base(&app);
    if !origin.is_empty() {
        return proxy(&app, &headers, &format!("{origin}/catalog/{platform}/catalog.json")).await;
    }
    let Some((data, _)) = app.data.catalog(&platform) else {
        return json_response_status(StatusCode::BAD_REQUEST, &failed("INVALID_PLATFORM"));
    };
    text_response("application/json; charset=utf-8", data.to_string())
}

async fn download_catalog_checksum(
    State(app): State<Arc<App>>,
    Path(platform): Path<String>,
    headers: HeaderMap,
) -> Response {
    let platform = platform.to_lowercase();
    if platform != "ios" && platform != "android" {
        return json_response_status(StatusCode::BAD_REQUEST, &failed("INVALID_PLATFORM"));
    }
    let origin = origin_base(&app);
    if !origin.is_empty() {
        return proxy(
            &app,
            &headers,
            &format!("{origin}/catalog/{platform}/catalog_checksum.json"),
        )
        .await;
    }
    let Some((_, checksum)) = app.data.catalog(&platform) else {
        return json_response_status(StatusCode::BAD_REQUEST, &failed("INVALID_PLATFORM"));
    };
    text_response("application/json; charset=utf-8", checksum.to_string())
}

async fn download_asset(
    State(app): State<Arc<App>>,
    Path((platform, path)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let platform = platform.to_lowercase();
    if platform != "ios" && platform != "android" {
        return json_response_status(StatusCode::BAD_REQUEST, &failed("INVALID_PLATFORM"));
    }
    let asset_path = normalize_asset_path(&path);
    if asset_path.is_empty() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let origin = origin_base(&app);
    if !origin.is_empty() {
        return proxy(
            &app,
            &headers,
            &format!("{origin}/assets/{platform}/{asset_path}"),
        )
        .await;
    }

    let Some(full_path) = app.data.asset_path(&platform, &asset_path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(mut file) = tokio::fs::File::open(&full_path).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(metadata) = file.metadata().await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let size = metadata.len();

    let range = header_text(&headers, "range").map(|value| value.to_string());
    if let Some(range) = range {
        let cleaned = range.replace("bytes=", "");
        let mut parts = cleaned.split('-');
        let start_text = parts.next().unwrap_or_default();
        let end_text = parts.next().unwrap_or_default();
        let start: i64 = start_text.parse().unwrap_or(-1);
        let end: i64 = if end_text.is_empty() {
            size as i64 - 1
        } else {
            end_text.parse().unwrap_or(-1)
        };
        if start < 0 || end < 0 || start >= size as i64 || start > end {
            let mut response = no_cache_headers(Response::builder().status(416))
                .body(Body::empty())
                .unwrap_or_else(|_| StatusCode::RANGE_NOT_SATISFIABLE.into_response());
            if let Ok(value) = HeaderValue::from_str(&format!("bytes */{size}")) {
                response
                    .headers_mut()
                    .insert(header::CONTENT_RANGE, value);
            }
            return response;
        }
        let length = (end - start + 1) as u64;
        let _ = file.seek(std::io::SeekFrom::Start(start as u64)).await;
        let mut response = no_cache_headers(
            Response::builder()
                .status(StatusCode::PARTIAL_CONTENT)
                .header(header::CONTENT_TYPE, "application/octet-stream")
                .header(header::CONTENT_LENGTH, length.to_string())
                .header(
                    header::CONTENT_RANGE,
                    format!("bytes {start}-{end}/{size}"),
                )
                .header(header::ACCEPT_RANGES, "bytes"),
        )
        .body(Body::from_stream(tokio_util::io::ReaderStream::new(
            file.take(length),
        )))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
        response.headers_mut().insert(
            header::ACCEPT_RANGES,
            HeaderValue::from_static("bytes"),
        );
        return response;
    }

    no_cache_headers(
        Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "application/octet-stream")
            .header(header::CONTENT_LENGTH, size.to_string())
            .header(header::ACCEPT_RANGES, "bytes"),
    )
    .body(Body::from_stream(tokio_util::io::ReaderStream::new(file)))
    .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn catalog(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let Some(user) = auth::auth_user(&app, &headers).await else {
        return encrypted_json(&app, &failed("USER_NOT_FOUND"));
    };
    let _ = user;
    let platform = header_text(&headers, "x-platform")
        .unwrap_or_default()
        .to_lowercase();
    if platform != "ios" && platform != "android" {
        return encrypted_json(&app, &failed("INVALID_PLATFORM"));
    }
    let version = app
        .data
        .catalog_metadata
        .get("version")
        .cloned()
        .unwrap_or(json!(0));
    encrypted_json(
        &app,
        &json!({
            "status": "OK",
            "url": {
                "catalog": resource_url(&app, &headers, &platform, "catalog", None),
                "checksum": resource_url(&app, &headers, &platform, "catalog_checksum", None),
            },
            "version": version,
        }),
    )
}

async fn sign(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let Some(user) = auth::auth_user(&app, &headers).await else {
        return encrypted_json(&app, &failed("USER_NOT_FOUND"));
    };
    let _ = user;
    let platform = header_text(&headers, "x-platform")
        .unwrap_or_default()
        .to_lowercase();
    if platform != "ios" && platform != "android" {
        return encrypted_json(&app, &failed("INVALID_PLATFORM"));
    }
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return encrypted_json(&app, &crate::http::missing_info());
    };
    let Some(urls) = payload.get("url_list").and_then(|value| value.as_array()) else {
        return encrypted_json(&app, &crate::http::missing_info());
    };
    let mut data = Map::new();
    for url in urls {
        if let Some(url) = url.as_str() {
            let asset_path = normalize_asset_path(url);
            data.insert(
                url.to_string(),
                Value::String(resource_url(&app, &headers, &platform, "asset", Some(&asset_path))),
            );
        }
    }
    encrypted_json(&app, &json!({ "status": "OK", "data": Value::Object(data) }))
}

async fn translation(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let Some(_user) = auth::auth_user(&app, &headers).await else {
        return encrypted_json(&app, &failed("USER_NOT_FOUND"));
    };
    encrypted_json(
        &app,
        &json!({ "status": "OK", "data": app.data.translation }),
    )
}

async fn songmeta(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let Some(_user) = auth::auth_user(&app, &headers).await else {
        return encrypted_json(&app, &failed("USER_NOT_FOUND"));
    };
    encrypted_json(&app, &json!({ "status": "OK", "data": app.data.song_meta }))
}

fn json_response_status(status: StatusCode, value: &Value) -> Response {
    crate::http::json_response_status(status, value)
}