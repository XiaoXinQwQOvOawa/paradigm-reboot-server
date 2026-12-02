use std::sync::atomic::AtomicI64;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::sync::mpsc;

use crate::app::App;
use crate::battle::linker::PlayerInfo;
use crate::battle::manager::{AtomicBoolWrap, OutMsg, PlayerHandle, StyleInfo};
use crate::battle::types::{is_client_message, normalize_chart_id};
use crate::http::{header_text, json_response, json_response_status, failed};
use crate::models::{BattleParticipation, User};
use crate::services::{auth, play, user_save};
use crate::util;

pub fn router() -> Router<Arc<App>> {
    Router::new()
        .route("/report", post(report))
        .route("/init_client", get(init_client))
        .route("/get_info", get(get_info))
        .route("/rank_list", get(rank_list))
        .route("/battle_ws", get(battle_ws))
}

fn decode_battle_body(app: &App, body: &Bytes) -> Option<Value> {
    let text = String::from_utf8_lossy(body).to_string();
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let json_text = if trimmed.starts_with('{') {
        trimmed.to_string()
    } else {
        app.battle_aes.decrypt_base64(trimmed)
    };
    serde_json::from_str(&json_text).ok()
}

async fn report(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let Some(user) = auth::battle_user(&app, &headers).await else {
        return json_response(&failed("USER_NOT_FOUND"));
    };
    let Some(payload) = decode_battle_body(&app, &body) else {
        return json_response_status(StatusCode::BAD_REQUEST, &json!({ "status": "failed", "code": "INVALID_REQUEST" }));
    };
    let room_id = payload.get("roomId").and_then(|value| value.as_str());
    let timestamp_ok = payload
        .get("timestamp")
        .and_then(|value| value.as_i64())
        .map(|value| value.abs() < 9_007_199_254_740_992)
        .unwrap_or(false);
    let Some(room_id) = room_id else {
        return json_response(&json!({ "status": "failed", "code": "INVALID_REQUEST" }));
    };
    if !timestamp_ok {
        return json_response(&json!({ "status": "failed", "code": "INVALID_REQUEST" }));
    }

    let filter = json!({ "userId": user.id_, "roomId": room_id });
    if app
        .store
        .find_one::<BattleParticipation>(&filter)
        .await
        .ok()
        .flatten()
        .is_none()
    {
        return json_response(&json!({ "status": "failed", "code": "INVALID_REQUEST" }));
    }
    let modified = app
        .store
        .update_one::<BattleParticipation>(
            &json!({ "userId": user.id_, "roomId": room_id, "reportedAt": Value::Null }),
            &json!({ "$set": { "reportedAt": util::iso(util::now()) } }),
        )
        .await
        .unwrap_or(0);
    if modified > 0 {
        json_response(&json!({ "status": "ok", "code": "OK" }))
    } else {
        json_response(&json!({ "status": "failed", "code": "ALREADY_REPORTED" }))
    }
}

async fn init_client(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let Some(user) = auth::battle_user(&app, &headers).await else {
        return json_response(&failed("USER_NOT_FOUND"));
    };
    let battle = &app.data.battle;
    let server_time = util::now_secs();
    let unban_time = util::secs(&user.battle_ban_until) as i64;
    if user.battle_banned && (unban_time == 0 || unban_time > server_time) {
        return json_response(&json!({
            "status": "error",
            "code": "BAN",
            "data": { "reason": "", "endTime": unban_time },
        }));
    }
    if !battle.enabled {
        return json_response(&json!({
            "status": "error",
            "code": "MAINTENANCE",
            "data": { "reason": "", "endTime": battle.end_time },
        }));
    }
    let season_status = if (server_time as f64) < battle.season_start_time {
        "NOT_STARTED"
    } else if server_time as f64 >= battle.season_end_time {
        "ENDED"
    } else {
        "STARTED"
    };
    json_response(&json!({
        "status": "ok",
        "code": "OK",
        "data": {
            "serverTime": server_time,
            "battleSeasonStatus": season_status,
            "battleSeasonId": battle.season_id,
            "battleSeasonStartTime": battle.season_start_time,
            "battleSeasonEndTime": battle.season_end_time,
            "battleEndTime": battle.end_time,
            "isNewUser": false,
        },
    }))
}

async fn get_info(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let Some(user) = auth::battle_user(&app, &headers).await else {
        return json_response(&failed("USER_NOT_FOUND"));
    };
    let battle = &app.data.battle;

    let users = app.store.find::<User>(&json!({}), None).await.unwrap_or_default();
    let rank = users
        .iter()
        .filter(|candidate| {
            candidate.battle_rating > user.battle_rating
                || (candidate.battle_rating == user.battle_rating
                    && candidate.id_ < user.id_)
        })
        .count();

    let ban_until = util::secs(&user.battle_ban_until) as i64;
    json_response(&json!({
        "status": "ok",
        "code": "OK",
        "data": {
            "isEnableBattle": battle.enabled,
            "timeSlot": battle.time_slots,
            "announcement": battle.announcement,
            "battleRating": user.battle_rating,
            "battleRatingRank": rank as i64 + 1,
            "isBanned": user.battle_banned && (ban_until == 0 || ban_until as f64 > util::secs(&util::now())),
            "unbanTime": ban_until,
        },
    }))
}

async fn rank_list(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let Some(user) = auth::battle_user(&app, &headers).await else {
        return json_response(&failed("USER_NOT_FOUND"));
    };
    let mut users = app.store.find::<User>(&json!({}), None).await.unwrap_or_default();
    users.sort_by(|a, b| {
        b.battle_rating
            .cmp(&a.battle_rating)
            .then_with(|| a.id_.cmp(&b.id_))
    });
    let user_rank = users
        .iter()
        .position(|candidate| candidate.id_ == user.id_)
        .map(|index| index + 1)
        .unwrap_or(0);

    let now = util::now_secs();
    let mut rank_list = Vec::with_capacity(users.len());
    for (index, candidate) in users.iter().enumerate() {
        let save = user_save::get_save(&app, candidate).await.ok();
        let data = save.map(|save| save.data).unwrap_or_default();
        let active_character = data
            .get("/dict/currentCharacter")
            .and_then(|value| value.as_str())
            .unwrap_or("para")
            .to_string();
        let active_skin = data
            .get(&format!("/dict/skin/active/{active_character}"))
            .and_then(|value| value.as_str())
            .unwrap_or("para/default")
            .to_string();
        let is_prd_online = app.config.paradigm_online_enabled
            && (app.config.paradigm_online_force_active
                || (candidate.prd_online && candidate.prd_online_time > now));
        rank_list.push(json!({
            "rank": index + 1,
            "username": candidate.username,
            "usernameMask": candidate.username_code.to_string(),
            "styleInfo": {
                "backgroundId": candidate.style.background,
                "titleId": candidate.style.title,
                "skinId": active_skin,
            },
            "rating": candidate.battle_rating,
            "isPrdOnline": is_prd_online,
        }));
    }

    json_response(&json!({
        "status": "ok",
        "code": "OK",
        "data": { "rankList": rank_list, "userRankIndex": user_rank },
    }))
}

async fn battle_ws(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    let Some(user) = auth::battle_user(&app, &headers).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let app = Arc::clone(&app);
    upgrade.on_upgrade(move |socket| handle_socket(app, user, socket))
}

async fn handle_socket(app: Arc<App>, user: User, socket: WebSocket) {
    let (mut sink, mut stream) = socket.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<OutMsg>();
    let aes = app.battle_aes.clone();
    let writer = tokio::spawn(async move {
        while let Some(message) = rx.recv().await {
            match message {
                OutMsg::Json(value) => {
                    let text = serde_json::to_string(&value).unwrap_or_else(|_| "{}".into());
                    let encoded = aes.encrypt_base64(&text);
                    if sink.send(Message::Text(encoded.into())).await.is_err() {
                        break;
                    }
                }
                OutMsg::Close => {
                    let _ = sink.close().await;
                    break;
                }
            }
        }
    });

    let battle_enabled = app.data.battle.enabled;
    let ban_until = util::secs(&user.battle_ban_until) as i64;
    if !battle_enabled
        || (user.battle_banned && (ban_until == 0 || ban_until as f64 > util::secs(&util::now())))
    {
        let _ = tx.send(OutMsg::Close);
        let _ = writer.await;
        return;
    }

    let mut player: Option<PlayerHandle> = None;
    let mut linker_info: Option<PlayerInfo> = None;
    let linker_mode = app.config.cross_decode_use_linker;
    let mut closed = false;

    while let Some(incoming) = stream.next().await {
        let raw = match incoming {
            Ok(Message::Text(text)) => text.to_string(),
            Ok(Message::Binary(bytes)) => String::from_utf8_lossy(&bytes).to_string(),
            Ok(Message::Close(_)) => break,
            Ok(_) => continue,
            Err(_) => break,
        };
        if let Some(existing) = &player {
            existing.last_seen.store(util::now_millis(), std::sync::atomic::Ordering::Relaxed);
        }
        let decrypted = app.battle_aes.decrypt_base64(&raw);
        let Ok(message) = serde_json::from_str::<Value>(&decrypted) else {
            continue;
        };
        if !is_client_message(&message) {
            continue;
        }
        let action = message
            .get("action")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string();
        let nonce = message
            .get("nonce")
            .and_then(|value| value.as_str())
            .map(|value| value.to_string());

        if action == "heartbeat" {
            if let Some(player) = &player {
                player.send_ack(nonce.as_deref());
            } else {
                let _ = tx.send(OutMsg::Json(json!({
                    "status": "ok",
                    "code": "OK",
                    "nonce": nonce.unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
                })));
            }
            continue;
        }

        if player.is_none() {
            let save = user_save::get_save(&app, &user).await.ok();
            let data = save.as_ref().map(|save| save.data.clone()).unwrap_or_default();
            let active_character = data
                .get("/dict/currentCharacter")
                .and_then(|value| value.as_str())
                .unwrap_or("para")
                .to_string();
            let active_skin = data
                .get(&format!("/dict/skin/active/{active_character}"))
                .and_then(|value| value.as_str())
                .unwrap_or("para/default")
                .to_string();
            let is_prd_online = app.config.paradigm_online_enabled
                && (app.config.paradigm_online_force_active
                    || (user.prd_online && user.prd_online_time > util::now_secs()));

            let handle = PlayerHandle {
                id: user.id_.clone(),
                username: user.username.clone(),
                username_mask: user.username_code.to_string(),
                level: Arc::new(AtomicI64::new(0)),
                rating: user.rating,
                battle_rating: user.battle_rating,
                is_prd_online: AtomicBoolWrap::new(is_prd_online),
                is_hidden_info: AtomicBoolWrap::new(false),
                is_hidden_rating: AtomicBoolWrap::new(false),
                last_seen: Arc::new(AtomicI64::new(util::now_millis())),
                style: StyleInfo {
                    skin: active_skin.clone(),
                    bg: user.style.background.clone(),
                    title: user.style.title.clone(),
                },
                tx: tx.clone(),
            };

            if linker_mode {
                let Some(linker) = app.linker.get().cloned() else {
                    let _ = tx.send(OutMsg::Close);
                    break;
                };
                let info = PlayerInfo {
                    id: user.id_.clone(),
                    connection_id: uuid::Uuid::new_v4().to_string(),
                    username: user.username.clone(),
                    username_mask: user.username_code.to_string(),
                    level: 0,
                    rating: user.rating,
                    battle_rating: user.battle_rating,
                    is_prd_online,
                    style: crate::battle::linker::PlayerStyle {
                        skin: active_skin,
                        bg: user.style.background.clone(),
                        title: user.style.title.clone(),
                    },
                };
                if !linker.add_user(handle.clone(), info.clone()) {
                    let _ = tx.send(OutMsg::Json(json!({
                        "status": "failed",
                        "code": "IN_BATTLE_ALREADY",
                        "nonce": nonce.unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
                    })));
                    let _ = tx.send(OutMsg::Close);
                    break;
                }
                linker_info = Some(info);
            }
            player = Some(handle);
        }

        let handle = player.clone().unwrap();

        if linker_mode {
            let Some(linker) = app.linker.get().cloned() else {
                let _ = tx.send(OutMsg::Close);
                break;
            };
            let Some(mut info) = linker_info.clone() else {
                continue;
            };
            if !linker.is_connected() {
                let _ = tx.send(OutMsg::Close);
                break;
            }
            if action == "startMatch" {
                info.level = message
                    .get("data")
                    .and_then(|data| data.get("playerLevel"))
                    .and_then(|value| value.as_i64())
                    .unwrap_or(0);
                linker_info = Some(info.clone());
            }
            if action == "cancelGame" || action == "gameIsOver" {
                handle.send_ack(nonce.as_deref());
                linker.forward_to_linker(&info, &message).await;
                linker.remove_user(&info.id, false);
                let _ = tx.send(OutMsg::Close);
                closed = true;
                break;
            } else {
                linker.forward_to_linker(&info, &message).await;
            }
            continue;
        }

        let Some(rooms) = app.rooms.get().cloned() else {
            continue;
        };
        let room = rooms.get_room_by_player_id(&handle.id);
        if room.is_none()
            && !matches!(action.as_str(), "startMatch" | "cancelGame" | "gameIsOver")
        {
            handle.send_error("NOT_IN_QUEUE", nonce.as_deref());
            continue;
        }

        match action.as_str() {
            "startMatch" => {
                if rooms.has_player(&handle.id) {
                    handle.send_error("IN_BATTLE_ALREADY", nonce.as_deref());
                    continue;
                }
                let data = message.get("data").cloned().unwrap_or(Value::Null);
                handle.level.store(
                    data.get("playerLevel")
                        .and_then(|value| value.as_i64())
                        .unwrap_or(0),
                    std::sync::atomic::Ordering::Relaxed,
                );
                handle.is_hidden_info.set(
                    data.get("isHiddenInfo")
                        .and_then(|value| value.as_bool())
                        .unwrap_or(false),
                );
                handle.is_hidden_rating.set(
                    data.get("isHiddenRating")
                        .and_then(|value| value.as_bool())
                        .unwrap_or(false),
                );
                if !rooms.add_player(handle.clone()) {
                    handle.send_error("IN_BATTLE_ALREADY", nonce.as_deref());
                    continue;
                }
            }
            "cancelGame" => {
                handle.send_ack(nonce.as_deref());
                rooms.remove_player(&handle.id);
                let _ = tx.send(OutMsg::Close);
                closed = true;
                break;
            }
            "banChart" => {
                let Some(room) = room else { continue };
                let index = message
                    .get("data")
                    .and_then(|data| data.get("chartIndex"))
                    .and_then(|value| value.as_i64())
                    .unwrap_or(0);
                if !room.on_player_set_ban(&handle.id, index) {
                    continue;
                }
            }
            "playerReady" => {
                let Some(room) = room else { continue };
                if !room.on_player_ready(&handle.id) {
                    continue;
                }
            }
            "updateScore" => {
                let Some(room) = room else { continue };
                let data = message.get("data").cloned().unwrap_or(Value::Null);
                if !room.on_player_update_score(&handle.id, &data) {
                    continue;
                }
            }
            "donePlaying" => {
                let Some(room) = room else { continue };
                if !room.on_player_done_playing(&handle.id, &message).await {
                    continue;
                }
            }
            "gameIsOver" => {
                handle.send_ack(nonce.as_deref());
                rooms.remove_player(&handle.id);
                let _ = tx.send(OutMsg::Close);
                closed = true;
                break;
            }
            _ => {}
        }
        handle.send_ack(nonce.as_deref());
    }

    if let Some(handle) = &player {
        if linker_mode {
            if let Some(linker) = app.linker.get() {
                linker.remove_user(&handle.id, true);
            }
        } else if let Some(rooms) = app.rooms.get() {
            rooms.remove_player(&handle.id);
        }
    }
    if !closed {
        let _ = tx.send(OutMsg::Close);
    }
    let _ = writer.await;
}

#[allow(dead_code)]
fn chart_matches(left: &str, right: &str) -> bool {
    normalize_chart_id(left) == normalize_chart_id(right)
}

#[allow(dead_code)]
async fn latest_play(app: &App, user_id: &str) -> Option<crate::models::PlayResult> {
    play::get_latest_play_since(app, user_id, util::now() - chrono::Duration::minutes(10))
        .await
        .ok()
        .flatten()
}

#[allow(dead_code)]
fn header_value(headers: &HeaderMap, name: &str) -> Option<String> {
    header_text(headers, name).map(|value| value.to_string())
}