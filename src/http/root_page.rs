use axum::response::Response;

use crate::http::html_response;

/// Friendly page served to browsers opening the root of the game API or the
/// battle server (the game client never requests `/`).
pub const ROOT_PAGE_HTML: &str = include_str!("root_page.html");

pub async fn root_page() -> Response {
    html_response(ROOT_PAGE_HTML)
}