use std::time::Duration;

use axum::http::HeaderMap;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use rand::Rng;
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::app::{ActionCode, App};
use crate::models::{User, Verify};
use crate::util;

type HmacSha256 = Hmac<Sha256>;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Claims {
    #[serde(rename = "userId")]
    pub user_id: String,
    pub email: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub exp: usize,
    pub iat: usize,
}

fn sign(secret: &str, input: &[u8]) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).unwrap_or_else(|_| {
        HmacSha256::new_from_slice(b"").expect("hmac accepts any key length")
    });
    mac.update(input);
    mac.finalize().into_bytes().to_vec()
}

fn encode_token(app: &App, user_id: &str, email: &str, kind: &str, ttl: Duration) -> String {
    let now = util::now_secs() as usize;
    let claims = Claims {
        user_id: user_id.to_string(),
        email: email.to_string(),
        kind: kind.to_string(),
        exp: now + ttl.as_secs() as usize,
        iat: now,
    };
    let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"HS256","typ":"JWT"}"#);
    let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).unwrap_or_default());
    let signing_input = format!("{header}.{payload}");
    let signature = URL_SAFE_NO_PAD.encode(sign(&app.config.jwt_secret, signing_input.as_bytes()));
    format!("{signing_input}.{signature}")
}

pub fn issue_auth_token(app: &App, user_id: &str, email: &str) -> String {
    encode_token(app, user_id, email, "auth", Duration::from_secs(24 * 60 * 60))
}

pub fn issue_battle_token(app: &App, user_id: &str, email: &str) -> String {
    encode_token(
        app,
        user_id,
        email,
        "battle_auth",
        Duration::from_secs(24 * 60 * 60),
    )
}

pub fn issue_api_token(app: &App, user_id: &str, email: &str) -> String {
    encode_token(app, user_id, email, "api", Duration::from_secs(12 * 60 * 60))
}

pub fn decode_token(app: &App, token: &str, ignore_expiration: bool) -> Option<Claims> {
    let mut parts = token.split('.');
    let header = parts.next()?;
    let payload = parts.next()?;
    let signature = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let header_value: serde_json::Value =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(header).ok()?).ok()?;
    if header_value.get("alg").and_then(|value| value.as_str()) != Some("HS256") {
        return None;
    }
    let signing_input = format!("{header}.{payload}");
    let expected = sign(&app.config.jwt_secret, signing_input.as_bytes());
    let provided = URL_SAFE_NO_PAD.decode(signature).ok()?;
    if expected.len() != provided.len() {
        return None;
    }
    let mut difference = 0u8;
    for (left, right) in expected.iter().zip(provided.iter()) {
        difference |= left ^ right;
    }
    if difference != 0 {
        return None;
    }
    let claims: Claims =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload).ok()?).ok()?;
    if !ignore_expiration && claims.exp < util::now_secs() as usize {
        return None;
    }
    Some(claims)
}

pub async fn auth_user(app: &App, headers: &HeaderMap) -> Option<User> {
    let token = headers.get("x-session")?.to_str().ok()?;
    let claims = decode_token(app, token, false)?;
    if claims.kind != "auth" {
        return None;
    }
    app.store.find_by_id::<User>(&claims.user_id).await.ok().flatten()
}

pub async fn auth_user_ignoring_expiration(app: &App, headers: &HeaderMap) -> Option<User> {
    let token = headers.get("x-session")?.to_str().ok()?;
    let claims = decode_token(app, token, true)?;
    if claims.kind != "auth" {
        return None;
    }
    app.store.find_by_id::<User>(&claims.user_id).await.ok().flatten()
}

pub async fn battle_user(app: &App, headers: &HeaderMap) -> Option<User> {
    let header = headers.get("authorization")?.to_str().ok()?;
    let token = header.get(7..).unwrap_or_default().trim();
    let claims = decode_token(app, token, false)?;
    if claims.kind != "battle_auth" {
        return None;
    }
    app.store.find_by_id::<User>(&claims.user_id).await.ok().flatten()
}

#[allow(dead_code)]
pub async fn api_user(app: &App, headers: &HeaderMap) -> Option<User> {
    let header = headers.get("x-auth-token")?.to_str().ok()?;
    let claims = decode_token(app, header, true)?;
    if claims.kind != "api" {
        return None;
    }
    app.store.find_by_id::<User>(&claims.user_id).await.ok().flatten()
}

pub fn api_key_ok(app: &App, headers: &HeaderMap) -> bool {
    match headers.get("x-api-key").and_then(|value| value.to_str().ok()) {
        Some(value) => value == app.config.api_key,
        None => false,
    }
}

pub async fn verify_password(app: &App, email: &str, password: &str) -> Option<User> {
    let user = app
        .store
        .find_one::<User>(&serde_json::json!({ "email": email }))
        .await
        .ok()
        .flatten()?;
    if verify_hash(password, &user.password_hash) {
        Some(user)
    } else {
        None
    }
}

pub fn hash_password(password: &str) -> String {
    bcrypt::hash(password, 10).unwrap_or_default()
}

pub fn verify_hash(password: &str, hash: &str) -> bool {
    if hash.is_empty() {
        return false;
    }
    bcrypt::verify(password, hash).unwrap_or(false)
}

pub fn create_action_code(map: &std::sync::Mutex<std::collections::HashMap<String, ActionCode>>, email: &str) -> Result<String, String> {
    let mut guard = map.lock().unwrap();
    if let Some(existing) = guard.get(email) {
        if existing.expires_at > util::now_millis() {
            return Err(format!("Email {email} already has an action code."));
        }
    }
    let code = rand::thread_rng().gen_range(100000..1000000).to_string();
    guard.insert(
        email.to_string(),
        ActionCode {
            code: code.clone(),
            expires_at: util::now_millis() + 5 * 60 * 1000,
        },
    );
    Ok(code)
}

pub fn verify_action_code(
    map: &std::sync::Mutex<std::collections::HashMap<String, ActionCode>>,
    email: &str,
    code: &str,
) -> (bool, bool) {
    let mut guard = map.lock().unwrap();
    if let Some(existing) = guard.get(email) {
        if existing.code != code {
            return (false, false);
        }
        if existing.expires_at < util::now_millis() {
            guard.remove(email);
            return (false, true);
        }
        guard.remove(email);
        return (true, false);
    }
    (false, false)
}

pub fn has_pending_action_code(
    map: &std::sync::Mutex<std::collections::HashMap<String, ActionCode>>,
    email: &str,
) -> bool {
    let guard = map.lock().unwrap();
    guard
        .get(email)
        .map(|entry| entry.expires_at > util::now_millis())
        .unwrap_or(false)
}

pub async fn create_verify_code(app: &App, email: &str) -> Result<String, String> {
    if get_verify_code(app, email).await.is_some() {
        return Err(format!("Email {email} already has a verify code."));
    }
    let code = uuid::Uuid::new_v4().to_string();
    let doc = Verify {
        code: code.clone(),
        email: email.to_string(),
        ..Default::default()
    };
    app.store
        .insert::<Verify>(doc)
        .await
        .map_err(|error| error.to_string())?;
    Ok(code)
}

pub async fn get_verify_code(app: &App, email: &str) -> Option<String> {
    let doc = app
        .store
        .find_one::<Verify>(&serde_json::json!({ "email": email }))
        .await
        .ok()
        .flatten()?;
    Some(doc.code)
}

pub async fn check_verify_code(app: &App, email: &str, code: &str) -> bool {
    let current = get_verify_code(app, email).await;
    if current.as_deref() == Some(code) {
        let _ = app
            .store
            .delete_one::<Verify>(&serde_json::json!({ "email": email }))
            .await;
        return true;
    }
    false
}