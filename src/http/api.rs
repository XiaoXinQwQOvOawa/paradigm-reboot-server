use std::collections::HashMap;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{delete, get, patch, post};
use axum::Router;
use serde_json::{json, Value};

use crate::app::App;
use crate::http::{plain_json, plain_json_status};
use crate::services::{auth, play, user};
use crate::util;

fn ok(data: Value) -> Response {
    plain_json(&json!({ "code": "OK", "data": data }))
}

fn ok_empty() -> Response {
    plain_json(&json!({ "code": "OK" }))
}

fn api_error(status: StatusCode, code: &str, message: &str) -> Response {
    plain_json_status(status, &json!({ "code": code, "message": message }))
}

fn unauthorized() -> Response {
    api_error(StatusCode::UNAUTHORIZED, "AUTH_ERROR", "Invalid API key.")
}

fn user_json(user: &crate::models::User) -> Value {
    json!({
        "_id": user.id_,
        "username": user.username,
        "usernameCode": user.username_code,
        "rating": user.rating,
        "eco": { "ac": user.eco.ac, "dp": user.eco.dp, "navi": user.eco.navi },
        "style": { "title": user.style.title, "background": user.style.background },
        "owned": {
            "titles": user.owned.titles.iter().map(|item| json!({
                "id": item.id,
                "acquiredAt": util::millis(&item.acquired_at),
                "new": item.new,
            })).collect::<Vec<_>>(),
            "backgrounds": user.owned.backgrounds.iter().map(|item| json!({
                "id": item.id,
                "acquiredAt": util::millis(&item.acquired_at),
                "new": item.new,
            })).collect::<Vec<_>>(),
            "purchases": user.owned.purchases.iter().map(|item| json!({
                "id": item.id,
                "acquiredAt": util::millis(&item.acquired_at),
                "new": item.new,
            })).collect::<Vec<_>>(),
        },
        "createdAt": util::millis(&user.created_at),
        "updatedAt": util::millis(&user.updated_at),
    })
}

pub fn router() -> Router<Arc<App>> {
    Router::new()
        .route("/songs/query", get(songs_query))
        .route("/users/batch", get(users_batch))
        .route("/users/auth/register", post(auth_register))
        .route("/users/auth/login", post(auth_login))
        .route("/users/auth/email/send_code", post(auth_send_code))
        .route(
            "/users/auth/email/{email}/has_pending_action",
            get(auth_has_pending_action),
        )
        .route("/users/auth/email/confirm", post(auth_confirm))
        .route("/users/auth/api_key", post(auth_api_key))
        .route("/users/token/me", get(token_me))
        .route("/users/email/{email}", get(users_get_by_email))
        .route("/users/email/{email}", patch(users_patch_by_email))
        .route("/users/{user_id}", get(users_get))
        .route("/users/{user_id}", patch(users_patch))
        .route("/users/{user_id}", delete(users_delete))
        .route("/plays/query", get(plays_query))
}

async fn songs_query(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if !auth::api_key_ok(&app, &headers) {
        return unauthorized();
    }

    if let Some(title) = query.get("title") {
        let needle = title.to_lowercase();
        let data: Vec<&crate::services::game_data::SongData> = app
            .data
            .songs
            .iter()
            .filter(|song| song.title.to_lowercase().contains(&needle))
            .collect();
        return ok(serde_json::to_value(data).unwrap_or(Value::Null));
    }
    if let Some(song_id) = query.get("songId") {
        let data = app.data.song(&format!("s/{song_id}"));
        return ok(serde_json::to_value(data).unwrap_or(Value::Null));
    }
    if let Some(song_ids) = query.get("songIds") {
        let ids: Vec<String> = song_ids
            .split(',')
            .map(|id| format!("s/{}", id.trim()))
            .collect();
        let data: Vec<&crate::services::game_data::SongData> = app
            .data
            .songs
            .iter()
            .filter(|song| ids.contains(&song.song_id))
            .collect();
        return ok(serde_json::to_value(data).unwrap_or(Value::Null));
    }
    ok(serde_json::to_value(&app.data.songs).unwrap_or(Value::Null))
}

async fn users_get(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Path(user_id): Path<String>,
) -> Response {
    if !auth::api_key_ok(&app, &headers) {
        return unauthorized();
    }
    match user::find_by_id(&app, &user_id).await {
        Ok(Some(user)) => ok(user_json(&user)),
        Ok(None) => api_error(StatusCode::NOT_FOUND, "USER_NOT_FOUND", "User not found."),
        Err(error) => api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL_ERROR",
            &error.to_string(),
        ),
    }
}

async fn users_patch(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Path(user_id): Path<String>,
    body: Bytes,
) -> Response {
    if !auth::api_key_ok(&app, &headers) {
        return unauthorized();
    }
    let Some(mut user) = user::find_by_id(&app, &user_id).await.ok().flatten() else {
        return api_error(StatusCode::NOT_FOUND, "USER_NOT_FOUND", "User not found.");
    };
    patch_user(&app, &mut user, &body, &user_id).await
}

async fn users_delete(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Path(user_id): Path<String>,
) -> Response {
    if !auth::api_key_ok(&app, &headers) {
        return unauthorized();
    }
    if user::find_by_id(&app, &user_id)
        .await
        .ok()
        .flatten()
        .is_none()
    {
        return api_error(StatusCode::NOT_FOUND, "USER_NOT_FOUND", "User not found.");
    }
    match user::delete_user(&app, &user_id).await {
        Ok(_) => ok_empty(),
        Err(error) => api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL_ERROR",
            &error.to_string(),
        ),
    }
}

async fn users_batch(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if !auth::api_key_ok(&app, &headers) {
        return unauthorized();
    }
    let Some(user_ids) = query.get("userIds") else {
        return api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            "User IDs are required.",
        );
    };
    let mut users = Vec::new();
    for id in user_ids.split(',').map(|id| id.trim()) {
        if let Ok(Some(user)) = user::find_by_id(&app, id).await {
            users.push(user_json(&user));
        }
    }
    ok(Value::Array(users))
}

async fn users_get_by_email(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Path(email): Path<String>,
) -> Response {
    if !auth::api_key_ok(&app, &headers) {
        return unauthorized();
    }
    match user::find_by_email(&app, &email).await {
        Ok(Some(user)) => ok(user_json(&user)),
        Ok(None) => api_error(StatusCode::NOT_FOUND, "USER_NOT_FOUND", "User not found."),
        Err(error) => api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL_ERROR",
            &error.to_string(),
        ),
    }
}

async fn users_patch_by_email(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Path(email): Path<String>,
    body: Bytes,
) -> Response {
    if !auth::api_key_ok(&app, &headers) {
        return unauthorized();
    }
    let Some(mut user) = user::find_by_email(&app, &email).await.ok().flatten() else {
        return api_error(StatusCode::NOT_FOUND, "USER_NOT_FOUND", "User not found.");
    };
    let user_id = user.id_.clone();
    patch_user(&app, &mut user, &body, &user_id).await
}

async fn patch_user(app: &App, user: &mut crate::models::User, body: &Bytes, user_id: &str) -> Response {
    let Ok(payload) = serde_json::from_slice::<Value>(body) else {
        return api_error(StatusCode::BAD_REQUEST, "INVALID_REQUEST", "Invalid body.");
    };
    let username = payload
        .get("username")
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .to_string();
    let username_code = payload
        .get("usernameCode")
        .and_then(|value| value.as_i64())
        .unwrap_or(0);
    let password = payload
        .get("password")
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .to_string();

    if !username.is_empty() && username_code != 0 {
        if let Ok(Some(existing)) =
            user::find_by_name_and_code(app, &username, username_code).await
        {
            if existing.id_ != user_id {
                return api_error(
                    StatusCode::CONFLICT,
                    "USERNAME_TAKEN",
                    "Username is already taken.",
                );
            }
        }
        if let Err(error) = user::change_username(app, user, &username, username_code).await {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL_ERROR",
                &error.to_string(),
            );
        }
    } else if !username.is_empty() || username_code != 0 {
        return api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            "Both username and usernameCode are required.",
        );
    }
    if !password.is_empty() {
        if let Err(error) = user::change_password(app, user, &password).await {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL_ERROR",
                &error.to_string(),
            );
        }
    }
    ok_empty()
}

async fn auth_register(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !auth::api_key_ok(&app, &headers) {
        return unauthorized();
    }
    let Ok(payload) = serde_json::from_slice::<Value>(&body) else {
        return api_error(StatusCode::BAD_REQUEST, "INVALID_REQUEST", "Invalid body.");
    };
    let email = payload
        .get("email")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    let password = payload
        .get("password")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    if email.is_empty() || password.is_empty() {
        return api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            "Email and password are required.",
        );
    }
    if user::find_by_email(&app, email)
        .await
        .ok()
        .flatten()
        .is_some()
    {
        return api_error(
            StatusCode::CONFLICT,
            "USER_ALREADY_EXISTS",
            "User already exists.",
        );
    }
    let mut created = match user::create_user(&app, email, password).await {
        Ok(created) => created,
        Err(error) => {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL_ERROR",
                &error.to_string(),
            )
        }
    };
    let _ = user::add_owned_item(&app, &mut created, "backgrounds", "BGDefault", true).await;
    let token = auth::issue_api_token(&app, &created.id_, &created.email);
    ok(json!({ "token": token, "userId": created.id_ }))
}

async fn auth_login(State(app): State<Arc<App>>, body: Bytes) -> Response {
    let Ok(payload) = serde_json::from_slice::<Value>(&body) else {
        return api_error(StatusCode::BAD_REQUEST, "INVALID_REQUEST", "Invalid body.");
    };
    let email = payload
        .get("email")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    let password = payload
        .get("password")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    if email.is_empty() || password.is_empty() {
        return api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            "Email and password are required.",
        );
    }
    let Some(user) = auth::verify_password(&app, email, password).await else {
        return api_error(
            StatusCode::UNAUTHORIZED,
            "INVALID_CREDENTIALS",
            "Invalid email or password.",
        );
    };
    let token = auth::issue_api_token(&app, &user.id_, &user.email);
    ok(json!({ "token": token, "userId": user.id_ }))
}

async fn auth_send_code(State(app): State<Arc<App>>, body: Bytes) -> Response {
    let Ok(payload) = serde_json::from_slice::<Value>(&body) else {
        return api_error(StatusCode::BAD_REQUEST, "INVALID_REQUEST", "Invalid body.");
    };
    let email = payload
        .get("email")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    if email.is_empty() {
        return api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            "Email is required.",
        );
    }
    let code = match auth::create_action_code(&app.api_action_codes, email) {
        Ok(code) => code,
        Err(_) => {
            return api_error(
                StatusCode::BAD_REQUEST,
                "INVALID_REQUEST",
                "Email already has an action code.",
            )
        }
    };
    if let Err(error) = app
        .mailer
        .send(
            &[email.to_string()],
            "Account action - Verification Code",
            &format!(
                "An application is requesting access to your account. Your verification code is: {code}"
            ),
            Some(&app.config.resend_from),
        )
        .await
    {
        return api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            &format!("Failed to send verification code email: {error}"),
        );
    }
    ok_empty()
}

async fn auth_has_pending_action(
    State(app): State<Arc<App>>,
    Path(email): Path<String>,
) -> Response {
    ok(json!({
        "hasPendingAction": auth::has_pending_action_code(&app.api_action_codes, &email),
    }))
}

async fn auth_confirm(State(app): State<Arc<App>>, body: Bytes) -> Response {
    let Ok(payload) = serde_json::from_slice::<Value>(&body) else {
        return api_error(StatusCode::BAD_REQUEST, "INVALID_REQUEST", "Invalid body.");
    };
    let email = payload
        .get("email")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    let code = payload
        .get("code")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    if email.is_empty() || code.is_empty() {
        return api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            "Email and code are required.",
        );
    }
    let (success, expired) = auth::verify_action_code(&app.api_action_codes, email, code);
    if !success {
        return if expired {
            api_error(StatusCode::UNAUTHORIZED, "CODE_EXPIRED", "The code has expired.")
        } else {
            api_error(StatusCode::UNAUTHORIZED, "INVALID_CODE", "The code is invalid.")
        };
    }
    let Some(user) = user::find_by_email(&app, email).await.ok().flatten() else {
        return api_error(StatusCode::NOT_FOUND, "USER_NOT_FOUND", "User not found.");
    };
    let token = auth::issue_api_token(&app, &user.id_, &user.email);
    ok(json!({ "token": token, "userId": user.id_ }))
}

async fn auth_api_key(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !auth::api_key_ok(&app, &headers) {
        return unauthorized();
    }
    let Ok(payload) = serde_json::from_slice::<Value>(&body) else {
        return api_error(StatusCode::BAD_REQUEST, "INVALID_REQUEST", "Invalid body.");
    };
    let email = payload
        .get("email")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    if email.is_empty() {
        return api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            "Email is required.",
        );
    }
    let Some(user) = user::find_by_email(&app, email).await.ok().flatten() else {
        return api_error(StatusCode::NOT_FOUND, "USER_NOT_FOUND", "User not found.");
    };
    let token = auth::issue_api_token(&app, &user.id_, &user.email);
    ok(json!({ "token": token, "userId": user.id_ }))
}

async fn token_me(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if !auth::api_key_ok(&app, &headers) {
        return unauthorized();
    }
    let Some(token) = query.get("authToken") else {
        return api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            "Auth token is required.",
        );
    };
    let Some(claims) = auth::decode_token(&app, token, true) else {
        return api_error(StatusCode::BAD_REQUEST, "INVALID_REQUEST", "Invalid token.");
    };
    if claims.kind != "auth" {
        return api_error(StatusCode::BAD_REQUEST, "INVALID_REQUEST", "Invalid token.");
    }
    match user::find_by_id(&app, &claims.user_id).await {
        Ok(Some(user)) => ok(user_json(&user)),
        Ok(None) => api_error(StatusCode::NOT_FOUND, "USER_NOT_FOUND", "User not found."),
        Err(error) => api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL_ERROR",
            &error.to_string(),
        ),
    }
}

async fn plays_query(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if !auth::api_key_ok(&app, &headers) {
        return unauthorized();
    }
    let Some(user_id) = query.get("userId").filter(|value| !value.is_empty()) else {
        return api_error(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            "User ID is required.",
        );
    };
    let Some(user) = user::find_by_id(&app, user_id).await.ok().flatten() else {
        return api_error(StatusCode::NOT_FOUND, "USER_NOT_FOUND", "User not found.");
    };
    let is_best = matches!(query.get("best").map(|v| v.as_str()), Some("true") | Some("1"));
    let plays = if is_best {
        play::get_best_plays(&app, &user).await
    } else {
        play::get_all_plays(&app, &user).await
    };
    let plays = match plays {
        Ok(plays) => plays,
        Err(error) => {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL_ERROR",
                &error.to_string(),
            )
        }
    };

    let data: Vec<Value> = plays
        .iter()
        .map(|play| {
            json!({
                "submittedAt": util::millis(&play.created_at),
                "chartId": play.chart_id,
                "score": play.score,
                "grade": play.grade,
                "combo": play.combo,
                "maxCombo": play.max_combo,
                "rating": play.rating,
                "stats": {
                    "decrypted": play.stats.decrypted,
                    "decryptedPlus": play.stats.decrypted_plus,
                    "received": play.stats.received,
                    "lost": play.stats.lost,
                }
            })
        })
        .collect();

    if let Some(song_id) = query.get("songId").filter(|value| !value.is_empty()) {
        let filtered: Vec<Value> = data
            .into_iter()
            .filter(|play| {
                play.get("chartId")
                    .and_then(|value| value.as_str())
                    .map(|chart| chart.starts_with(song_id))
                    .unwrap_or(false)
            })
            .collect();
        return ok(Value::Array(filtered));
    }
    ok(Value::Array(data))
}