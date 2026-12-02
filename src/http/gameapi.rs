use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde_json::{json, Map, Value};

use crate::app::App;
use crate::http::{
    decode_body, encrypted_json, failed, header_text, json_response, missing_info,
};
use crate::models::{Mail, User};
use crate::services::game_data::{product_type_to_number, purchase_cost};
use crate::services::{announcement, auth, mail, play, rank_play, user, user_save};
use crate::util;

macro_rules! require_user {
    ($app:expr, $headers:expr) => {
        match auth::auth_user(&$app, &$headers).await {
            Some(user) => user,
            None => return encrypted_json(&$app, &failed("USER_NOT_FOUND")),
        }
    };
}

fn enc(app: &App, value: Value) -> Response {
    encrypted_json(app, &value)
}

pub fn router() -> Router<Arc<App>> {
    Router::new()
        .route("/global.json", get(global_json))
        .route("/user/register/send_code", post(register_send_code))
        .route("/user/register/verify", post(register_verify))
        .route("/user/register/confirm", post(register_confirm))
        .route("/user/login/status", post(login_status))
        .route("/user/migration", post(migration))
        .route("/user/login/password", post(login_password))
        .route("/user/login/email/send_code", post(login_send_code))
        .route("/user/login/email/confirm", post(login_email_confirm))
        .route("/user/refresh_token", post(refresh_token))
        .route("/server/check", get(server_check))
        .route("/server/play/upload_result", post(upload_result))
        .route("/server/play/get_best", get(get_best))
        .route("/server/maimaipass_event/status", get(maimaipass_status))
        .route("/server/rank/special_rank_remain", get(rank_special))
        .route("/server/rank/list", get(rank_list))
        .route("/server/rank/query_info", post(rank_query_info))
        .route("/server/rank/start_play", post(rank_start_play))
        .route("/server/rank/rank_result", post(rank_result))
        .route("/server/user/login", get(user_login))
        .route("/server/user/set_name", post(set_name))
        .route("/server/user/init_client", get(init_client))
        .route("/server/user/get_info", get(get_info))
        .route("/server/user/get_anno_list", get(get_anno_list))
        .route("/server/user/add_coin", post(add_coin))
        .route("/server/user/gift_code", post(gift_code))
        .route("/server/user/unlock_style", post(unlock_style))
        .route("/server/user/update_style", post(update_style))
        .route("/server/user/get_mail", get(get_mail))
        .route("/server/user/read_mail", post(read_mail))
        .route("/server/user/get_mail_item", post(get_mail_item))
        .route("/server/user/update_save", post(update_save))
        .route("/server/user/sync_save", get(sync_save))
        .route("/server/user/read_anno", post(read_anno))
        .route("/server/user/get_style_list", get(get_style_list))
        .route("/server/user/read_style", post(read_style))
        .route("/server/shop/purchase", post(shop_purchase))
        .route("/server/shop/buy_coin", post(buy_coin))
        .route("/server/shop/get_list", get(shop_list))
        .route("/server/prdonline/purchase_list", get(prd_purchase_list))
        .route("/server/prdonline/get_b50", get(prd_b50))
        .route("/server/prdonline/purchase", post(prd_purchase))
        .route("/server/mail/get_list", get(mail_list))
        .route("/server/mail/read_mail", post(mail_read))
        .route("/server/mail/get_mail_item", post(mail_get_item))
        .route("/server/mail/set_favorite", post(mail_set_favorite))
        .route("/server/mail/delete_mail", post(mail_delete))
        .route("/server/mail/delete_all", get(mail_delete_all))
        .route("/server/main05_event/config", get(main05_config))
        .route("/server/main05_event/event_status", get(main05_status))
        .route("/server/main05_event/start_challenge", get(main05_start))
        .merge(super::hotassets::router())
}

async fn global_json() -> Response {
    json_response(&json!({
        "mainServer": {
            "startTime": 0,
            "endTime": 0,
            "isInMaintenance": false,
            "tipsMsg": { "zh": "", "tc": "", "en": "", "jp": "" },
        },
        "battleServer": {
            "startTime": 0,
            "endTime": 0,
            "isInMaintenance": false,
            "tipsMsg": { "zh": "", "tc": "", "en": "", "jp": "" },
        },
    }))
}

fn body_json(body: &Bytes) -> Option<Value> {
    if body.is_empty() {
        return Some(Value::Null);
    }
    serde_json::from_slice(body).ok()
}

// ------------------------------------------------------------------ /user

async fn register_send_code(State(app): State<Arc<App>>, body: Bytes) -> Response {
    if !app.config.game_registration_enabled {
        return json_response(&failed("REGISTRATION_DISABLED"));
    }
    let Some(payload) = body_json(&body) else {
        return json_response(&missing_info());
    };
    let email = payload
        .get("email")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    let code = match auth::create_action_code(&app.action_codes, email) {
        Ok(code) => code,
        Err(error) => {
            return json_response(&json!({ "status": "error", "msg": error }));
        }
    };
    if app.mailer.is_debug() {
        tracing::info!("[mail:debug] register code for {}: {}", email, code);
    }

    let subject = "Account action - Verification Code";
    let text =
        format!("You're trying to register your account. Your verification code is: {code}");
    if let Err(error) = app
        .mailer
        .send(&[email.to_string()], subject, &text, Some(&app.config.resend_from))
        .await
    {
        return json_response(&json!({ "status": "error", "msg": error }));
    }

    let mut response = json!({ "status": "success", "code": "OK", "data": {} });
    if app.mailer.is_debug() {
        response["debugCode"] = Value::String(code);
    }
    json_response(&response)
}

async fn register_verify(State(app): State<Arc<App>>, body: Bytes) -> Response {
    if !app.config.game_registration_enabled {
        return json_response(&failed("REGISTRATION_DISABLED"));
    }
    let Some(payload) = body_json(&body) else {
        return json_response(&missing_info());
    };
    let email = payload
        .get("email")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    let action_code = payload
        .get("actionCode")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    let (success, expired) = auth::verify_action_code(&app.action_codes, email, action_code);
    if !success {
        return json_response(&failed(if expired { "CODE_EXPIRED" } else { "INVALID_CODE" }));
    }

    let verify_code = match auth::get_verify_code(&app, email).await {
        Some(code) => code,
        None => match auth::create_verify_code(&app, email).await {
            Ok(code) => code,
            Err(error) => return json_response(&json!({ "status": "error", "msg": error })),
        },
    };
    json_response(&json!({
        "status": "success",
        "code": "OK",
        "verifyCode": verify_code,
        "data": { "verifyCode": verify_code },
    }))
}

async fn register_confirm(State(app): State<Arc<App>>, body: Bytes) -> Response {
    if !app.config.game_registration_enabled {
        return json_response(&failed("REGISTRATION_DISABLED"));
    }
    let Some(payload) = body_json(&body) else {
        return json_response(&missing_info());
    };
    let email = payload
        .get("email")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    let verify_code = payload
        .get("verifyCode")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    let password = payload
        .get("password")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    if !auth::check_verify_code(&app, email, verify_code).await {
        return json_response(&failed("INVALID_VERIFY_CODE"));
    }
    if user::find_by_email(&app, email)
        .await
        .ok()
        .flatten()
        .is_some()
    {
        return json_response(&failed("EMAIL_ALREADY_EXISTS"));
    }
    if let Err(error) = user::create_user(&app, email, password).await {
        tracing::error!(error = %error, "failed to create user");
        return json_response(&failed("INTERNAL_ERROR"));
    }
    json_response(&json!({ "status": "success", "code": "OK", "data": {} }))
}

async fn login_status(State(app): State<Arc<App>>, body: Bytes) -> Response {
    let Some(payload) = body_json(&body) else {
        return json_response(&missing_info());
    };
    let email = payload
        .get("email")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    if user::find_by_email(&app, email)
        .await
        .ok()
        .flatten()
        .is_none()
    {
        return json_response(&failed("USER_NOT_FOUND"));
    }
    json_response(&json!({
        "status": "success",
        "code": "OK",
        "canBeLoginByPassword": true,
        "data": { "canBeLoginByPassword": true },
    }))
}

async fn migration(State(app): State<Arc<App>>, body: Bytes) -> Response {
    let Some(payload) = body_json(&body) else {
        return json_response(&failed("INVALID_REQUEST"));
    };
    let email = payload.get("email").and_then(|value| value.as_str());
    let password = payload.get("password").and_then(|value| value.as_str());
    let (Some(email), Some(password)) = (email, password) else {
        return json_response(&failed("INVALID_REQUEST"));
    };
    let Some(user) = auth::verify_password(&app, email, password).await else {
        return json_response(&failed("MIGRATION_FAILED"));
    };
    let auth_token = auth::issue_auth_token(&app, &user.id_, &user.email);
    json_response(&json!({
        "status": "success",
        "code": "OK",
        "authToken": auth_token,
        "sure_migrated": true,
        "data": { "authToken": auth_token, "sure_migrated": true },
    }))
}

async fn login_password(State(app): State<Arc<App>>, body: Bytes) -> Response {
    let Some(payload) = body_json(&body) else {
        return json_response(&missing_info());
    };
    let email = payload
        .get("email")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    let password = payload
        .get("password")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    let Some(user) = auth::verify_password(&app, email, password).await else {
        return json_response(&failed("EMAIL_OR_PASSWORD_MISMATCH"));
    };
    let auth_token = auth::issue_auth_token(&app, &user.id_, email);
    json_response(&json!({
        "status": "success",
        "code": "OK",
        "authToken": auth_token,
        "data": { "authToken": auth_token },
    }))
}

async fn login_send_code(State(app): State<Arc<App>>, body: Bytes) -> Response {
    let Some(payload) = body_json(&body) else {
        return json_response(&missing_info());
    };
    let email = payload
        .get("email")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    let code = match auth::create_action_code(&app.action_codes, email) {
        Ok(code) => code,
        Err(error) => return json_response(&json!({ "status": "error", "msg": error })),
    };
    if app.mailer.is_debug() {
        tracing::info!("[mail:debug] login code for {}: {}", email, code);
    }
    let subject = "Account action - Verification Code";
    let text = format!("You're trying to login into your account. Your verification code is: {code}");
    if let Err(error) = app
        .mailer
        .send(&[email.to_string()], subject, &text, Some(&app.config.resend_from))
        .await
    {
        return json_response(&json!({ "status": "error", "msg": error }));
    }
    let mut response = json!({ "status": "success", "code": "OK", "data": {} });
    if app.mailer.is_debug() {
        response["debugCode"] = Value::String(code);
    }
    json_response(&response)
}

async fn login_email_confirm(State(app): State<Arc<App>>, body: Bytes) -> Response {
    let Some(payload) = body_json(&body) else {
        return json_response(&missing_info());
    };
    let email = payload
        .get("email")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    let action_code = payload
        .get("actionCode")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    let (success, expired) = auth::verify_action_code(&app.action_codes, email, action_code);
    if !success {
        return json_response(&failed(if expired { "CODE_EXPIRED" } else { "INVALID_CODE" }));
    }
    let Some(user) = user::find_by_email(&app, email).await.ok().flatten() else {
        return json_response(&failed("USER_NOT_FOUND"));
    };
    let auth_token = auth::issue_auth_token(&app, &user.id_, email);
    json_response(&json!({
        "status": "success",
        "code": "OK",
        "authToken": auth_token,
        "data": { "authToken": auth_token },
    }))
}

async fn refresh_token(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let Some(user) = auth::auth_user_ignoring_expiration(&app, &headers).await else {
        return encrypted_json(&app, &failed("USER_NOT_FOUND"));
    };
    let auth_token = auth::issue_auth_token(&app, &user.id_, &user.email);
    enc(
        &app,
        json!({
            "status": "success",
            "code": "OK",
            "authToken": auth_token,
            "data": { "authToken": auth_token },
        }),
    )
}

// ------------------------------------------------------------- /server/play

async fn server_check() -> Response {
    axum::http::StatusCode::OK.into_response()
}

fn paradigm_online_active(app: &App, user: &User, now: i64) -> bool {
    app.config.paradigm_online_enabled
        && (app.config.paradigm_online_force_active
            || (user.prd_online && user.prd_online_time > now))
}

fn number(body: &Value, key: &str) -> Option<f64> {
    body.get(key).and_then(|value| match value {
        Value::Number(number) => number.as_f64(),
        _ => None,
    })
}

fn integer(body: &Value, key: &str) -> Option<i64> {
    body.get(key).and_then(|value| match value {
        Value::Number(number) => number
            .as_i64()
            .or_else(|| number.as_f64().map(|f| f as i64)),
        _ => None,
    })
}

async fn upload_result(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let mut user = require_user!(app, headers);
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return enc(&app, missing_info());
    };

    let chart_id = payload
        .get("chart_id")
        .and_then(|value| value.as_str())
        .map(|value| value.to_string());
    let numeric_fields = [
        "score",
        "grade",
        "combo",
        "max_combo",
        "decrypted_plus_count",
        "decrypted_count",
        "received_count",
        "lost_count",
    ];
    let Some(chart_id) = chart_id else {
        return enc(&app, missing_info());
    };
    if numeric_fields
        .iter()
        .any(|field| number(&payload, field).is_none())
    {
        return enc(&app, missing_info());
    }

    let score = integer(&payload, "score").unwrap_or(0);
    let grade = integer(&payload, "grade").unwrap_or(0);
    let combo = integer(&payload, "combo").unwrap_or(0);
    let max_combo = integer(&payload, "max_combo").unwrap_or(0);
    let decrypted_plus = integer(&payload, "decrypted_plus_count").unwrap_or(0);
    let decrypted = integer(&payload, "decrypted_count").unwrap_or(0);
    let received = integer(&payload, "received_count").unwrap_or(0);
    let lost = integer(&payload, "lost_count").unwrap_or(0);

    let submitted = match play::submit_play(
        &app,
        &mut user,
        &chart_id,
        score,
        grade,
        combo,
        max_combo,
        decrypted_plus,
        decrypted,
        received,
        lost,
    )
    .await
    {
        Ok(play) => play,
        Err(error) => {
            tracing::error!(error = %error, "failed to submit play");
            return enc(&app, json!({ "status": "error", "msg": "Internal error" }));
        }
    };

    let best = play::get_chart_best_play(&app, &user, &chart_id)
        .await
        .ok()
        .flatten();
    let Some(best) = best else {
        return enc(&app, json!({ "status": "error", "msg": "Internal error" }));
    };
    let is_best = best.score == score;
    let stats_map = play::get_chart_play_stats_for_charts(&app, &user, &[chart_id.clone()])
        .await
        .unwrap_or_default();
    let stats = stats_map.get(&chart_id).cloned().unwrap_or_default();
    let now = util::now_secs();
    let online = paradigm_online_active(&app, &user, now);
    let (mut season, _) = play::get_best_plays_by_season(&app, &user)
        .await
        .unwrap_or_default();
    season.sort_by(|a, b| b.rating.cmp(&a.rating));
    let is_b15 = online
        && is_best
        && best.created_at == submitted.created_at
        && season
            .iter()
            .take(15)
            .any(|play| play.chart_id == chart_id);

    let max_rating = if online {
        app.data.max_chart_rating(&chart_id)
    } else {
        -1.0
    };

    enc(
        &app,
        json!({
            "status": "OK",
            "result_id": submitted.id_,
            "play_statistic": {
                "decrypted": stats.total_decrypted,
                "received": stats.total_received,
                "lost": stats.total_lost,
                "play_times": stats.play_times,
            },
            "rating": user.rating,
            "single_rating": if online { submitted.rating } else { -1 },
            "is_b15": is_b15,
            "max_rating": max_rating,
            "is_best": is_best,
            "best_result": {
                "create_time": util::secs(&best.created_at),
                "chart_id": chart_id,
                "score": best.score,
                "grade": best.grade,
                "rating": best.rating,
                "combo": best.combo,
                "max_combo": best.max_combo,
                "decrypted_plus_count": best.stats.decrypted_plus,
                "decrypted_count": best.stats.decrypted,
                "received_count": best.stats.received,
                "lost_count": best.stats.lost,
            }
        }),
    )
}

async fn get_best(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let user = require_user!(app, headers);
    let Ok(best_plays) = play::get_best_plays(&app, &user).await else {
        return enc(&app, json!({ "status": "error", "msg": "Internal error" }));
    };
    if best_plays.is_empty() {
        return enc(&app, json!({ "status": "OK", "data": [] }));
    }
    let chart_ids: Vec<String> = best_plays.iter().map(|play| play.chart_id.clone()).collect();
    let stats_map = play::get_chart_play_stats_for_charts(&app, &user, &chart_ids)
        .await
        .unwrap_or_default();
    let now = util::now_secs();
    let online = paradigm_online_active(&app, &user, now);

    let data: Vec<Value> = best_plays
        .iter()
        .map(|play| {
            let stats = stats_map.get(&play.chart_id).cloned().unwrap_or_default();
            let max_rating = if online {
                app.data.max_chart_rating(&play.chart_id)
            } else {
                -1.0
            };
            json!({
                "create_time": util::secs(&play.created_at),
                "chart_id": play.chart_id,
                "score": play.score,
                "grade": play.grade,
                "rating": play.rating,
                "max_rating": max_rating,
                "combo": play.combo,
                "max_combo": play.max_combo,
                "decrypted_count": play.stats.decrypted,
                "decrypted_plus_count": play.stats.decrypted_plus,
                "received_count": play.stats.received,
                "lost_count": play.stats.lost,
                "play_statistic": {
                    "decrypted": stats.total_decrypted,
                    "received": stats.total_received,
                    "lost": stats.total_lost,
                    "play_times": stats.play_times,
                }
            })
        })
        .collect();

    enc(&app, json!({ "status": "OK", "data": data }))
}

async fn maimaipass_status(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let _user = require_user!(app, headers);
    enc(&app, json!({ "status": "OK", "amount": 0, "is_purchased": false }))
}

// ------------------------------------------------------------- /server/rank

async fn rank_special(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let _user = require_user!(app, headers);
    let mut data: Vec<Value> = [
        "special_megarex_02",
        "special_megarex_01",
        "special_lanota_02",
        "special_lanota_01",
        "special_finding_hoppe_02",
        "special_finding_hoppe_01",
        "special_voez_02",
        "special_voez_01",
        "special_cytus2_02",
        "special_cytus2_01",
        "special_wacca_02",
        "special_wacca_01",
        "special_megarex2_02",
        "special_megarex2_01",
    ]
    .iter()
    .map(|id| json!({ "id": id, "is_time_limited": false, "until_time": 0 }))
    .collect();
    data.push(json!({ "id": "special_diversesystem_02", "is_time_limited": true, "until_time": 1792728000 }));
    data.push(json!({ "id": "special_diversesystem_01", "is_time_limited": true, "until_time": 1792728000 }));
    enc(&app, json!({ "status": "ok", "data": data }))
}

async fn rank_list(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let _user = require_user!(app, headers);
    let data: Vec<Value> = app
        .data
        .ranks
        .iter()
        .map(|item| {
            let diff_type = if item.id.ends_with("_01") {
                2
            } else if item.id.ends_with("_02") {
                1
            } else {
                0
            };
            json!({
                "is_new": false,
                "is_time_limited": item.until_time > 0.0,
                "id": item.id,
                "level": item.level,
                "type": item.kind,
                "diff_type": diff_type,
                "until_time": item.until_time,
                "play_cost_type": 1,
                "max_hp": 1000000,
                "borders": item.borders,
                "star_borders": item.star_borders,
                "chart_list": item.charts,
                "challenge_reward": item.rewards.iter().map(|reward| {
                    let reward_type = match reward.reward.r#type.as_str() {
                        "dp" => "0",
                        "title" => "1",
                        "background" => "2",
                        _ => "0",
                    };
                    json!({
                        "id": reward.id,
                        "condition_params": ["1", format_number(reward.star)],
                        "reward_params": [reward_type, format_number_value(&reward.reward.value)],
                    })
                }).collect::<Vec<_>>(),
                "unlock_tag": item.unlock_tag,
                "gauge_type": item.gauge.kind,
                "decrypted": item.gauge.values.decrypted,
                "received": item.gauge.values.received,
                "lost": item.gauge.values.lost,
            })
        })
        .collect();
    enc(&app, json!({ "status": "ok", "data": data }))
}

fn format_number(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

fn format_number_value(value: &Value) -> String {
    match value {
        Value::Number(number) => {
            if let Some(int) = number.as_i64() {
                int.to_string()
            } else {
                format_number(number.as_f64().unwrap_or(0.0))
            }
        }
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

async fn rank_query_info(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let user = require_user!(app, headers);
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return enc(&app, missing_info());
    };
    let Some(rank_ids) = payload.get("rank_id_list").and_then(|value| value.as_array()) else {
        return enc(&app, missing_info());
    };
    let rank_ids: Vec<String> = rank_ids
        .iter()
        .filter_map(|value| value.as_str().map(|s| s.to_string()))
        .collect();
    if rank_ids.len() != payload["rank_id_list"].as_array().map(|a| a.len()).unwrap_or(0) {
        return enc(&app, missing_info());
    }

    let contest = json!({ "contest_id": "", "stage": 1 });
    if rank_ids.is_empty() {
        return enc(&app, json!({ "status": "ok", "data": [], "contest_info": contest }));
    }
    if rank_ids
        .iter()
        .any(|id| app.data.rank(id).is_none())
    {
        return enc(&app, json!({ "status": "error", "msg": "Rank not found" }));
    }

    let data: Vec<Value> = rank_ids
        .iter()
        .map(|rank_id| {
            let result = user::find_rank_result_by_id(&user, rank_id);
            let rank_data = app.data.rank(rank_id);
            json!({
                "id": rank_id,
                "clear_state": result.map(|r| r.clear_state).unwrap_or(0),
                "fc_ad_state": result.map(|r| r.fc_ad_state).unwrap_or(0),
                "get_reward_id_list": result.map(|r| r.claimed_rewards.clone()).unwrap_or_default(),
                "max_view_chart_count": result.map(|r| r.max_view_chart_count).unwrap_or(0),
                "pass_star_count": result.map(|r| r.passed_stars).unwrap_or(0),
                "play_cost": rank_data.map(|r| r.cost).unwrap_or(0.0),
                "result_total_score": result.map(|r| r.total_score).unwrap_or(0),
            })
        })
        .collect();

    enc(&app, json!({ "status": "ok", "data": data, "contest_info": contest }))
}

async fn rank_start_play(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let mut user = require_user!(app, headers);
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return enc(&app, missing_info());
    };
    let Some(rank_id) = payload.get("rank_id").and_then(|value| value.as_str()) else {
        return enc(&app, missing_info());
    };
    let Some(rank_data) = app.data.rank(rank_id) else {
        return enc(&app, json!({ "status": "error", "msg": "Rank not found" }));
    };
    let cost = rank_data.cost;
    let eco = match rank_data.play_cost_type.as_str() {
        "dp" => user.eco.dp as f64,
        "navi" => user.eco.navi as f64,
        _ => user.eco.ac as f64,
    };
    if cost > eco {
        return enc(&app, json!({ "status": "failed" }));
    }
    let eco_type = if rank_data.play_cost_type.is_empty() {
        "dp"
    } else {
        rank_data.play_cost_type.as_str()
    };
    if let Err(error) = user::add_economy(&app, &mut user, eco_type, -(cost as i64)).await {
        tracing::error!(error = %error, "failed to charge rank cost");
    }
    let session = match rank_play::create_rank_play(&app, &user, rank_id).await {
        Ok(session) => session,
        Err(error) => {
            tracing::error!(error = %error, "failed to create rank play");
            return enc(&app, json!({ "status": "failed" }));
        }
    };
    if let Err(error) = user::set_rank_session(&app, &mut user, &session.id_).await {
        tracing::error!(error = %error, "failed to set rank session");
    }
    enc(&app, json!({ "status": "ok", "play_id": session.id_ }))
}

async fn rank_result(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let mut user = require_user!(app, headers);
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return enc(&app, missing_info());
    };
    let Some(play_id) = payload.get("play_id").and_then(|value| value.as_str()) else {
        return enc(&app, missing_info());
    };
    let Some(is_passed) = payload.get("is_passed").and_then(|value| value.as_bool()) else {
        return enc(&app, missing_info());
    };
    let Some(pass_star_count) = integer(&payload, "pass_star_count") else {
        return enc(&app, missing_info());
    };
    let Some(reward_list) = payload.get("get_reward_list").and_then(|value| value.as_array())
    else {
        return enc(&app, missing_info());
    };
    let Some(result_ids) = payload.get("result_id_list").and_then(|value| value.as_array()) else {
        return enc(&app, missing_info());
    };
    let get_reward_list: Vec<String> = reward_list
        .iter()
        .filter_map(|value| value.as_str().map(|s| s.to_string()))
        .collect();
    let result_id_list: Vec<String> = result_ids
        .iter()
        .filter_map(|value| value.as_str().map(|s| s.to_string()))
        .collect();
    if get_reward_list.len() != reward_list.len() || result_id_list.len() != result_ids.len() {
        return enc(&app, missing_info());
    }

    if user.current_rank_session.is_empty() || play_id != user.current_rank_session {
        return enc(&app, json!({ "status": "failed" }));
    }

    let Some(play_data) = rank_play::get_current_rank_play_session(&app, &user)
        .await
        .ok()
        .flatten()
    else {
        return enc(&app, json!({ "status": "failed" }));
    };

    let mut total_score = play_data.score;
    let mut passed_stars = pass_star_count;
    let mut max_view_chart_count = result_id_list.len() as i64;
    let mut claimed_rewards: Vec<String> = vec![];
    let mut clear_state = 0i64;

    if let Some(existing) = user::find_rank_result_by_id(&user, &play_data.rank_id) {
        total_score = total_score.max(existing.total_score);
        passed_stars = passed_stars.max(existing.passed_stars);
        max_view_chart_count = max_view_chart_count.max(existing.max_view_chart_count);
        claimed_rewards = existing.claimed_rewards.clone();
        clear_state = existing.clear_state;
    }
    if clear_state != 2 {
        clear_state = if is_passed { 2 } else { 1 };
    }

    let mut got_new_style = false;
    if let Some(rank_data) = app.data.rank(&play_data.rank_id) {
        for reward in &rank_data.rewards {
            if claimed_rewards.contains(&reward.id) || get_reward_list.contains(&reward.id) {
                continue;
            }
            if reward.star > passed_stars as f64 {
                continue;
            }
            claimed_rewards.push(reward.id.clone());
            match reward.reward.r#type.as_str() {
                "dp" => {
                    if let Some(value) = util::as_i64(&reward.reward.value) {
                        let _ = user::add_economy(&app, &mut user, "dp", value).await;
                    }
                }
                "title" => {
                    if let Some(value) = reward.reward.value.as_str() {
                        if !user.owned.titles.iter().any(|item| item.id == value) {
                            let _ = user::add_owned_item(&app, &mut user, "titles", value, true).await;
                        }
                        got_new_style = true;
                    }
                }
                "background" => {
                    if let Some(value) = reward.reward.value.as_str() {
                        if !user.owned.backgrounds.iter().any(|item| item.id == value) {
                            let _ =
                                user::add_owned_item(&app, &mut user, "backgrounds", value, true).await;
                        }
                        got_new_style = true;
                    }
                }
                _ => {}
            }
        }
    }

    let mut fc_ad_state = 0i64;
    let mut fc_count = 0;
    let mut ad_count = 0;
    for result_id in &play_data.result_ids {
        let Some(result) = play::get_chart_play_by_id(&app, &user, result_id)
            .await
            .ok()
            .flatten()
        else {
            break;
        };
        if result.stats.lost == 0 {
            fc_count += 1;
            if result.stats.received == 0 {
                ad_count += 1;
            }
        }
    }
    if ad_count == play_data.result_ids.len() {
        fc_ad_state = 2;
    } else if fc_count == play_data.result_ids.len() {
        fc_ad_state = 1;
    }

    if let Err(error) = user::set_rank_result(
        &app,
        &mut user,
        &play_data.rank_id,
        total_score,
        clear_state,
        fc_ad_state,
        passed_stars,
        max_view_chart_count,
        claimed_rewards,
    )
    .await
    {
        tracing::error!(error = %error, "failed to set rank result");
    }

    let mut max_clear = 0i64;
    for result in &user.ranks_result {
        if result.clear_state == 2 && result.id.starts_with("common_season02_") {
            let suffix = result.id.rsplit('_').next().unwrap_or("0").parse::<i64>();
            if let Ok(suffix) = suffix {
                max_clear = max_clear.max(suffix);
            }
        }
    }
    let _ = user::update_max_cleared_common_challenge(&app, &mut user, max_clear).await;
    let _ = user::set_rank_session(&app, &mut user, "").await;

    let new_result = user::find_rank_result_by_id(&user, &play_data.rank_id).cloned();
    let rank_query_info = new_result.map(|result| {
        json!({
            "id": play_data.rank_id,
            "clear_state": result.clear_state,
            "fc_ad_state": result.fc_ad_state,
            "get_reward_id_list": result.claimed_rewards,
            "is_passed": if result.clear_state == 2 { Value::Bool(true) } else { Value::Null },
            "max_view_chart_count": result.max_view_chart_count,
            "pass_star_count": result.passed_stars,
            "play_cost": app.data.rank(&play_data.rank_id).map(|r| r.cost).unwrap_or(0.0),
            "result_total_score": result.total_score,
        })
    });

    enc(
        &app,
        json!({
            "status": "ok",
            "eco": { "ac": user.eco.ac, "dp": user.eco.dp, "navi": user.eco.navi },
            "has_new_style": got_new_style,
            "max_clear_common_challenge": max_clear,
            "rank_query_info": rank_query_info,
        }),
    )
}

// --------------------------------------------------------- /server/user

async fn user_login(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let user = require_user!(app, headers);
    let battle_token = auth::issue_battle_token(&app, &user.id_, &user.email);
    let device_id = header_text(&headers, "x-device-id").unwrap_or_default();
    enc(
        &app,
        json!({
            "status": "OK",
            "api_min_ver": 97,
            "first_login": !user.has_set_username,
            "last_device_id": device_id,
            "latest_ver": 99,
            "battle_token": battle_token,
            "web_token": "",
            "timestamp": util::now_secs(),
        }),
    )
}

async fn set_name(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let mut user = require_user!(app, headers);
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return enc(&app, json!({ "status": "failed", "reason": 1 }));
    };
    let Some(name) = payload.get("name").and_then(|value| value.as_str()) else {
        return enc(&app, json!({ "status": "failed", "reason": 1 }));
    };
    let username = name.trim();
    if username.is_empty() {
        return enc(&app, json!({ "status": "failed", "reason": 1 }));
    }
    if user.has_set_username {
        return enc(&app, json!({ "status": "failed", "reason": 4 }));
    }
    if let Err(error) = user::set_initial_username(&app, &mut user, username).await {
        tracing::error!(error = %error, "failed to set username");
        return enc(&app, json!({ "status": "failed", "reason": 1 }));
    }
    enc(
        &app,
        json!({
            "status": "OK",
            "username": user.username,
            "username_id": user.username_code.to_string(),
        }),
    )
}

fn purchases_list(app: &App, discounted: bool) -> Value {
    let mut purchases = Map::new();
    for (id, item) in &app.data.purchases_typed {
        purchases.insert(
            id.clone(),
            json!({
                "discount": {
                    "after_discount": item.discount.after_discount,
                    "before_discount": item.discount.before_discount,
                    "discount_time": item.discount.discount_time,
                    "enable": item.discount.enable,
                    "discount_in_web": false,
                },
                "limited_time": item.limited_time,
                "money_count": if discounted { purchase_cost(item) } else { item.cost },
                "money_type": item.money_type,
                "product_type": product_type_to_number(item.product_type.as_deref()),
                "start_time": item.start_time,
            }),
        );
    }
    Value::Object(purchases)
}

fn style_entries(user: &User) -> Value {
    json!({
        "title": user.owned.titles.iter().map(|item| json!({
            "get_time": util::secs(&item.acquired_at),
            "id": item.id,
            "is_new": item.new,
        })).collect::<Vec<_>>(),
        "background": user.owned.backgrounds.iter().map(|item| json!({
            "get_time": util::secs(&item.acquired_at),
            "id": item.id,
            "is_new": item.new,
        })).collect::<Vec<_>>(),
    })
}

async fn init_client(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let mut user = require_user!(app, headers);

    if let Err(error) = play::update_player_rating(&app, &mut user).await {
        tracing::error!(error = %error, "failed to update rating");
    }

    if !user.owned.backgrounds.iter().any(|item| item.id == "BGDefault") {
        let _ = user::add_owned_item(&app, &mut user, "backgrounds", "BGDefault", false).await;
    } else if user
        .owned
        .backgrounds
        .iter()
        .any(|item| item.id == "BGDefault" && item.new)
    {
        let _ = user::set_has_read_owned_item(&app, &mut user, "backgrounds", "BGDefault").await;
    }

    let purchases = purchases_list(&app, false);

    let mut save = match user_save::get_save(&app, &user).await {
        Ok(save) => save,
        Err(error) => {
            tracing::error!(error = %error, "failed to read save");
            return enc(&app, json!({ "status": "failed", "code": "INTERNAL_ERROR" }));
        }
    };
    let _ = mail::ensure_stormy_rage_mail(&app, &mut user, Some(save.clone())).await;

    let gigantomachina = save
        .data
        .get("/trackunlock/s/gigantomachina")
        .cloned()
        .map(|value| match value {
            Value::Number(number) => number.as_f64().unwrap_or(0.0),
            Value::String(text) => text.parse::<f64>().unwrap_or(0.0),
            _ => 0.0,
        })
        .unwrap_or(0.0);
    if gigantomachina != 1039.0 {
        let _ = user_save::set_save(&app, &mut user, "/trackunlock/s/gigantomachina", json!(1039)).await;
        save.data.insert("/trackunlock/s/gigantomachina".into(), json!(1039));
    }

    let now = util::now_secs();
    let (online, expire) = if app.config.paradigm_online_enabled {
        if app.config.paradigm_online_force_active {
            let expire = if user.prd_online_time == 0 {
                4_102_444_800
            } else {
                user.prd_online_time
            };
            (true, expire)
        } else {
            let active = user.prd_online && user.prd_online_time > now;
            (active, if active { user.prd_online_time } else { 0 })
        }
    } else {
        (false, 0)
    };

    let best_plays = play::get_best_plays(&app, &user).await.unwrap_or_default();
    let chart_ids: Vec<String> = best_plays.iter().map(|play| play.chart_id.clone()).collect();
    let stats_map = play::get_chart_play_stats_for_charts(&app, &user, &chart_ids)
        .await
        .unwrap_or_default();
    let (mut season, mut other) = play::get_best_plays_by_season(&app, &user)
        .await
        .unwrap_or_default();
    season.sort_by(|a, b| b.rating.cmp(&a.rating));
    other.sort_by(|a, b| b.rating.cmp(&a.rating));

    let map_play = |play: &crate::models::PlayResult, index: usize| -> Option<Value> {
        let mut parts = play.chart_id.splitn(3, '/');
        let prefix = parts.next()?;
        let song_name = parts.next()?;
        let difficulty = parts.next()?;
        let parsed = app.data.difficulty_number(difficulty)?;
        Some(json!({
            "index": index + 1,
            "id": format!("{prefix}/{song_name}"),
            "difficulty": parsed,
            "score": play.score,
            "rating": play.rating,
            "grade": play.grade,
        }))
    };

    let top_season: Vec<Value> = season
        .iter()
        .filter(|play| play.chart_id.split('/').nth(2) != Some("chaotic"))
        .take(15)
        .enumerate()
        .filter_map(|(index, play)| map_play(play, index))
        .collect();
    let top_other: Vec<Value> = other
        .iter()
        .filter(|play| play.chart_id.split('/').nth(2) != Some("chaotic"))
        .take(35)
        .enumerate()
        .filter_map(|(index, play)| map_play(play, index))
        .collect();

    let highest_rating = app.data.highest_rating();
    let style_list = style_entries(&user);
    let title_ids: Vec<String> = user
        .owned
        .titles
        .iter()
        .filter(|item| item.new)
        .map(|item| item.id.clone())
        .collect();
    let background_ids: Vec<String> = user
        .owned
        .backgrounds
        .iter()
        .filter(|item| item.new)
        .map(|item| item.id.clone())
        .collect();
    for id in title_ids {
        let _ = user::set_has_read_owned_item(&app, &mut user, "titles", &id).await;
    }
    for id in background_ids {
        let _ = user::set_has_read_owned_item(&app, &mut user, "backgrounds", &id).await;
    }

    let unread = mail::get_unread_mails(&app, &user)
        .await
        .map(|mails| !mails.is_empty())
        .unwrap_or(false);
    let max_anno = announcement::max_unread_level(&app, &user);

    let best_result: Vec<Value> = best_plays
        .iter()
        .map(|play| {
            let stats = stats_map.get(&play.chart_id).cloned().unwrap_or_default();
            let max_rating = if online {
                app.data.max_chart_rating(&play.chart_id)
            } else {
                -1.0
            };
            json!({
                "create_time": util::secs(&play.created_at),
                "chart_id": play.chart_id,
                "score": play.score,
                "grade": play.grade,
                "rating": play.rating,
                "max_rating": max_rating,
                "combo": play.combo,
                "max_combo": play.max_combo,
                "decrypted_count": play.stats.decrypted,
                "decrypted_plus_count": play.stats.decrypted_plus,
                "received_count": play.stats.received,
                "lost_count": play.stats.lost,
                "play_statistic": {
                    "decrypted": stats.total_decrypted,
                    "received": stats.total_received,
                    "lost": stats.total_lost,
                    "play_times": stats.play_times,
                }
            })
        })
        .collect();

    let user_info = json!({
        "timestamp": util::now_secs(),
        "username": user.username,
        "username_id": user.username_code.to_string(),
        "rating": user.rating,
        "eco": { "ac": user.eco.ac, "dp": user.eco.dp, "navi": user.eco.navi },
        "style": { "title": user.style.title, "background": user.style.background },
        "own_item": user.owned.purchases.iter().map(|item| item.id.clone()).collect::<Vec<_>>(),
        "has_unread_mail": unread,
        "is_fool_sp": 0,
        "max_clear_common_challenge": user.max_cleared_common_challenge,
        "max_unread_anno_level": max_anno,
        "shika": false,
        "prd_online": online,
        "prd_online_time": expire,
        "prd_bind_account": true,
    });

    let save_payload = json!({
        "save_time": util::secs(&save.updated_at),
        "data": Value::Object(save.data.clone()),
    });

    enc(
        &app,
        json!({
            "status": "OK",
            "user_info": user_info,
            "save": save_payload,
            "best_result": best_result,
            "style_list": style_list,
            "purchase_list": purchases,
            "po_b50": {
                "past": if online { Value::Array(top_other) } else { json!([]) },
                "now": if online { Value::Array(top_season) } else { json!([]) },
                "highest_rating": highest_rating,
            }
        }),
    )
}

async fn get_info(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let mut user = require_user!(app, headers);
    if !user.current_rank_session.is_empty() {
        let _ = user::set_rank_session(&app, &mut user, "").await;
    }

    let now = util::now_secs();
    let (online, expire) = if app.config.paradigm_online_enabled {
        if app.config.paradigm_online_force_active {
            let expire = if user.prd_online_time == 0 {
                4_102_444_800
            } else {
                user.prd_online_time
            };
            (true, expire)
        } else {
            let active = user.prd_online && user.prd_online_time > now;
            (active, if active { user.prd_online_time } else { 0 })
        }
    } else {
        (false, 0)
    };

    let unread = mail::get_unread_mails(&app, &user)
        .await
        .map(|mails| !mails.is_empty())
        .unwrap_or(false);
    let max_anno = announcement::max_unread_level(&app, &user);

    enc(
        &app,
        json!({
            "status": "OK",
            "timestamp": util::now_secs(),
            "username": user.username,
            "username_id": user.username_code.to_string(),
            "rating": user.rating,
            "eco": { "ac": user.eco.ac, "dp": user.eco.dp, "navi": user.eco.navi },
            "style": { "title": user.style.title, "background": user.style.background },
            "own_item": user.owned.purchases.iter().map(|item| item.id.clone()).collect::<Vec<_>>(),
            "has_unread_mail": unread,
            "is_fool_sp": 0,
            "max_clear_common_challenge": user.max_cleared_common_challenge,
            "max_unread_anno_level": max_anno,
            "shika": false,
            "prd_online": online,
            "prd_online_time": expire,
            "prd_bind_account": true,
        }),
    )
}

async fn get_anno_list(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let user = require_user!(app, headers);
    enc(
        &app,
        json!({ "status": "OK", "data": announcement::announcements(&app, &user) }),
    )
}

async fn add_coin(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let mut user = require_user!(app, headers);
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return enc(&app, missing_info());
    };
    let Some(coins) = payload.get("coin_list").and_then(|value| value.as_array()) else {
        return enc(&app, missing_info());
    };
    let mut parsed: Vec<(String, i64)> = Vec::new();
    for coin in coins {
        let Some(kind) = coin.get("type").and_then(|value| value.as_str()) else {
            return enc(&app, missing_info());
        };
        if !matches!(kind, "ac" | "dp" | "navi") {
            return enc(&app, missing_info());
        }
        let Some(count) = coin.get("count").and_then(util::as_i64) else {
            return enc(&app, missing_info());
        };
        parsed.push((kind.to_string(), count));
    }
    for (kind, count) in parsed {
        let _ = user::add_economy(&app, &mut user, &kind, count).await;
    }
    enc(
        &app,
        json!({
            "status": "OK",
            "eco": { "ac": user.eco.ac, "dp": user.eco.dp, "navi": user.eco.navi },
        }),
    )
}

async fn gift_code(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let _user = require_user!(app, headers);
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return enc(&app, missing_info());
    };
    let Some(code) = payload.get("code").and_then(|value| value.as_str()) else {
        return enc(&app, missing_info());
    };
    if code.is_empty() {
        return enc(&app, missing_info());
    }
    enc(&app, json!({ "status": "failed", "reason": 1 }))
}

async fn unlock_style(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let mut user = require_user!(app, headers);
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return enc(&app, missing_info());
    };
    let Some(style_id) = payload.get("style_id").and_then(|value| value.as_str()) else {
        return enc(&app, missing_info());
    };
    let style_type = if payload.get("style_type").and_then(|value| value.as_str()) == Some("title")
    {
        "titles"
    } else {
        "backgrounds"
    };
    let _ = user::add_owned_item(&app, &mut user, style_type, style_id, true).await;
    enc(&app, json!({ "status": "OK" }))
}

async fn update_style(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let mut user = require_user!(app, headers);
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return enc(&app, missing_info());
    };
    let Some(updates) = payload.get("update_list").and_then(|value| value.as_array()) else {
        return enc(&app, missing_info());
    };
    let mut parsed: Vec<(String, String)> = Vec::new();
    for item in updates {
        let Some(style_type) = item.get("style_type").and_then(|value| value.as_str()) else {
            return enc(&app, json!({ "status": "error", "msg": "Bad argument" }));
        };
        if style_type != "title" && style_type != "background" {
            return enc(&app, json!({ "status": "error", "msg": "Bad argument" }));
        }
        let Some(style_id) = item.get("style_id").and_then(|value| value.as_str()) else {
            return enc(&app, json!({ "status": "error", "msg": "Bad argument" }));
        };
        parsed.push((style_type.to_string(), style_id.to_string()));
    }
    for (style_type, style_id) in parsed {
        let _ = user::change_style(&app, &mut user, &style_type, &style_id).await;
    }
    enc(
        &app,
        json!({
            "status": "OK",
            "style": {
                "now_title": user.style.title,
                "now_background": user.style.background,
                "now_skin": "para/default",
            }
        }),
    )
}

fn format_mail(user: &User, mail_doc: &Mail, items: Vec<Value>) -> Value {
    json!({
        "mail_id": mail_doc.id,
        "send_time": util::secs(&mail_doc.created_at),
        "expire_time": util::secs(&mail_doc.expire_at),
        "sender_name": mail_doc.sender,
        "title": mail_doc.title,
        "content": mail_doc.content,
        "item": items,
        "link": mail_doc.link.iter().map(|link| json!({
            "text": link.text,
            "addr": link.addr,
        })).collect::<Vec<_>>(),
        "is_get_item": user.mails_claimed.contains(&mail_doc.id),
        "is_read": user.mails_read.contains(&mail_doc.id),
        "is_favorite": user.mails_favorite.contains(&mail_doc.id),
    })
}

async fn get_mail(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let mut user = require_user!(app, headers);
    let _ = mail::ensure_stormy_rage_mail(&app, &mut user, None).await;
    let mails = match mail::get_mails(&app, &user).await {
        Ok(mails) => mails,
        Err(error) => {
            tracing::error!(error = %error, "failed to list mails");
            return enc(&app, failed("INTERNAL_ERROR"));
        }
    };
    let data: Vec<Value> = mails
        .iter()
        .map(|mail_doc| format_mail(&user, mail_doc, mail::visible_mail_items(mail_doc)))
        .collect();
    enc(&app, json!({ "status": "OK", "mail": data }))
}

async fn read_mail(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let mut user = require_user!(app, headers);
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return enc(&app, missing_info());
    };
    let Some(mail_id) = payload.get("mail_id").and_then(|value| value.as_str()) else {
        return enc(&app, missing_info());
    };
    if mail::get_mails(&app, &user)
        .await
        .unwrap_or_default()
        .iter()
        .all(|mail_doc| mail_doc.id != mail_id)
    {
        return enc(&app, json!({ "status": "failed" }));
    }
    let remaining = match mail::read_mail(&app, &mut user, mail_id).await {
        Ok(mails) => mails,
        Err(error) => {
            tracing::error!(error = %error, "failed to read mail");
            return enc(&app, json!({ "status": "failed" }));
        }
    };
    let data: Vec<Value> = remaining
        .iter()
        .map(|mail_doc| format_mail(&user, mail_doc, mail::visible_mail_items(mail_doc)))
        .collect();
    enc(&app, json!({ "status": "OK", "mail": data }))
}

async fn get_mail_item(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let mut user = require_user!(app, headers);
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return enc(&app, missing_info());
    };
    let Some(mail_id) = payload.get("mail_id").and_then(|value| value.as_str()) else {
        return enc(&app, missing_info());
    };
    match mail::get_mail_items(&app, &user, mail_id).await {
        Ok(Some(_)) => {}
        _ => return enc(&app, json!({ "status": "failed" })),
    }
    let _ = mail::claim_mail(&app, &mut user, mail_id).await;
    enc(&app, json!({ "status": "OK" }))
}

async fn update_save(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let mut user = require_user!(app, headers);
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return enc(&app, missing_info());
    };
    let Some(update_data) = payload.get("update_data").and_then(|value| value.as_object())
    else {
        return enc(&app, missing_info());
    };
    if let Err(error) = user_save::set_saves(&app, &mut user, update_data).await {
        tracing::error!(error = %error, "failed to update saves");
        return enc(&app, json!({ "status": "failed" }));
    }
    let eco_operation = payload.get("eco_operation");
    if let Some(dp) = eco_operation
        .and_then(|value| value.get("dp"))
        .and_then(util::as_i64)
        .filter(|value| *value != 0)
    {
        let _ = user::add_economy(&app, &mut user, "dp", dp).await;
    }
    if let Some(navi) = eco_operation
        .and_then(|value| value.get("navi"))
        .and_then(util::as_i64)
        .filter(|value| *value != 0)
    {
        let _ = user::add_economy(&app, &mut user, "navi", navi).await;
    }
    enc(
        &app,
        json!({
            "status": "OK",
            "eco": { "ac": user.eco.ac, "dp": user.eco.dp, "navi": user.eco.navi },
        }),
    )
}

async fn sync_save(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let user = require_user!(app, headers);
    let save = match user_save::get_save(&app, &user).await {
        Ok(save) => save,
        Err(error) => {
            tracing::error!(error = %error, "failed to read save");
            return enc(&app, json!({ "status": "failed" }));
        }
    };
    enc(
        &app,
        json!({
            "status": "OK",
            "save_time": util::secs(&save.updated_at),
            "data": Value::Object(save.data),
        }),
    )
}

async fn read_anno(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let mut user = require_user!(app, headers);
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return enc(&app, missing_info());
    };
    let Some(anno_id) = payload.get("anno_id").and_then(|value| value.as_str()) else {
        return enc(&app, missing_info());
    };
    if anno_id.is_empty() {
        return enc(&app, missing_info());
    }
    let _ = user::read_announcement(&app, &mut user, anno_id).await;
    enc(&app, json!({ "status": "OK" }))
}

async fn get_style_list(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let user = require_user!(app, headers);
    enc(&app, json!({ "status": "OK", "data": style_entries(&user) }))
}

async fn read_style(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let mut user = require_user!(app, headers);
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return enc(&app, missing_info());
    };
    let Some(styles) = payload.get("style_list").and_then(|value| value.as_array()) else {
        return enc(&app, missing_info());
    };
    let mut ids: Vec<String> = Vec::new();
    for item in styles {
        let Some(style_id) = item.get("style_id").and_then(|value| value.as_str()) else {
            return enc(&app, missing_info());
        };
        let type_text = item
            .get("style_type")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_lowercase();
        if !type_text.starts_with("title") && !type_text.starts_with("background") {
            continue;
        }
        ids.push(style_id.to_string());
    }
    for id in ids {
        let _ = user::set_has_read_owned_item(&app, &mut user, "titles", &id).await;
        let _ = user::set_has_read_owned_item(&app, &mut user, "backgrounds", &id).await;
    }
    enc(&app, json!({ "status": "OK" }))
}

// --------------------------------------------------------------- /server/shop

fn eco_json(user: &User) -> Value {
    json!({ "ac": user.eco.ac, "dp": user.eco.dp, "navi": user.eco.navi })
}

async fn shop_purchase(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let mut user = require_user!(app, headers);
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return enc(&app, missing_info());
    };
    let Some(item_id) = payload.get("item_id").and_then(|value| value.as_str()) else {
        return enc(&app, missing_info());
    };
    let Some(purchase) = app.data.purchase(item_id) else {
        return enc(&app, json!({ "status": "error", "msg": "Item not found" }));
    };
    if user.owned.purchases.iter().any(|item| item.id == item_id) {
        return enc(&app, json!({ "status": "failed", "reason": "ALREADY_OWNED" }));
    }
    let cost = purchase_cost(purchase);
    let balance = match purchase.money_type.as_str() {
        "dp" => user.eco.dp as f64,
        "navi" => user.eco.navi as f64,
        _ => user.eco.ac as f64,
    };
    if cost > balance {
        return enc(&app, json!({ "status": "failed" }));
    }
    let eco_type = if purchase.money_type.is_empty() {
        "ac"
    } else {
        purchase.money_type.as_str()
    };
    let _ = user::add_economy(&app, &mut user, eco_type, -(cost as i64)).await;
    let _ = user::add_owned_item(&app, &mut user, "purchases", item_id, true).await;
    enc(&app, json!({ "status": "OK", "eco": eco_json(&user) }))
}

async fn buy_coin(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let mut user = require_user!(app, headers);
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return enc(&app, missing_info());
    };
    let Some(gear) = integer(&payload, "gear") else {
        return enc(&app, missing_info());
    };
    let Some(gear_data) = app.data.gear(gear) else {
        return enc(&app, json!({ "status": "error", "msg": "Gear not found" }));
    };
    if gear_data.cost > user.eco.ac as f64 {
        return enc(&app, json!({ "status": "failed" }));
    }
    let _ = user::add_economy(&app, &mut user, "ac", -(gear_data.cost as i64)).await;
    let _ = user::add_economy(&app, &mut user, "dp", gear_data.dp as i64).await;
    enc(&app, json!({ "status": "OK", "eco": eco_json(&user) }))
}

async fn shop_list(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let _user = require_user!(app, headers);
    let mut purchases = Map::new();
    for (id, item) in &app.data.purchases_typed {
        purchases.insert(
            id.clone(),
            json!({
                "discount": {
                    "after_discount": item.discount.after_discount,
                    "before_discount": item.discount.before_discount,
                    "discount_time": item.discount.discount_time,
                    "enable": item.discount.enable,
                    "discount_in_web": false,
                },
                "limited_time": item.limited_time,
                "money_count": purchase_cost(item),
                "money_type": item.money_type,
                "product_type": product_type_to_number(item.product_type.as_deref()),
                "start_time": item.start_time,
            }),
        );
    }
    enc(&app, Value::Object(purchases))
}

// ----------------------------------------------------------- /server/prdonline

async fn prd_purchase_list(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let _user = require_user!(app, headers);
    let infos: Vec<Value> = app
        .data
        .prd_online_purchases
        .iter()
        .map(|item| {
            json!({
                "price": item.price,
                "days": item.days,
                "reward_point": item.reward_point,
                "gear": item.gear,
            })
        })
        .collect();
    enc(&app, json!({ "status": "OK", "purchased_infos": infos }))
}

fn b50_entry(app: &App, play: &crate::models::PlayResult, index: usize) -> Option<Value> {
    let mut parts = play.chart_id.splitn(3, '/');
    let prefix = parts.next()?;
    let song_name = parts.next()?;
    let difficulty = parts.next()?;
    let parsed = app.data.difficulty_number(difficulty)?;
    Some(json!({
        "index": index + 1,
        "id": format!("{prefix}/{song_name}"),
        "difficulty": parsed,
        "score": play.score,
        "rating": play.rating,
        "grade": play.grade,
    }))
}

async fn prd_b50(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let user = require_user!(app, headers);
    let now = util::now_secs();
    let online = paradigm_online_active(&app, &user, now);
    let (mut season, mut other) = play::get_best_plays_by_season(&app, &user)
        .await
        .unwrap_or_default();
    season.sort_by(|a, b| b.rating.cmp(&a.rating));
    other.sort_by(|a, b| b.rating.cmp(&a.rating));

    let top_season: Vec<Value> = season
        .iter()
        .filter(|play| play.chart_id.split('/').nth(2) != Some("chaotic"))
        .take(15)
        .enumerate()
        .filter_map(|(index, play)| b50_entry(&app, play, index))
        .collect();
    let top_other: Vec<Value> = other
        .iter()
        .filter(|play| play.chart_id.split('/').nth(2) != Some("chaotic"))
        .take(35)
        .enumerate()
        .filter_map(|(index, play)| b50_entry(&app, play, index))
        .collect();

    enc(
        &app,
        json!({
            "status": "OK",
            "past": if online { Value::Array(top_other) } else { json!([]) },
            "now": if online { Value::Array(top_season) } else { json!([]) },
            "highest_rating": app.data.highest_rating(),
        }),
    )
}

async fn prd_purchase(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let mut user = require_user!(app, headers);
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return enc(&app, missing_info());
    };
    let Some(gear) = integer(&payload, "gear") else {
        return enc(&app, missing_info());
    };
    let Some(tier) = app
        .data
        .prd_online_purchases
        .iter()
        .find(|item| item.gear == gear)
    else {
        return enc(&app, json!({ "status": "error", "msg": "Gear not found" }));
    };
    if (user.eco.ac as f64) < tier.price {
        return enc(&app, json!({ "status": "failed" }));
    }
    let _ = user::add_economy(&app, &mut user, "ac", -(tier.price as i64)).await;

    let now = util::now_secs();
    let current_expire = now.max(user.prd_online_time);
    let new_expire = current_expire + tier.days * 86_400;
    if let Ok(Some(updated)) = app
        .store
        .find_by_id_and_update::<User>(
            &user.id_,
            &json!({ "prdOnline": true, "prdOnlineTime": new_expire }),
            false,
        )
        .await
    {
        user.prd_online = updated.prd_online;
        user.prd_online_time = updated.prd_online_time;
    }

    enc(
        &app,
        json!({
            "status": "OK",
            "eco": eco_json(&user),
            "timestamp": now,
            "expire_time": new_expire,
        }),
    )
}

// --------------------------------------------------------------- /server/mail

fn format_mail_entry(user: &User, mail_doc: &Mail) -> Value {
    format_mail(user, mail_doc, mail::visible_mail_items(mail_doc))
}

async fn mail_list(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let mut user = require_user!(app, headers);
    let _ = mail::ensure_stormy_rage_mail(&app, &mut user, None).await;
    let mails = mail::get_mails(&app, &user).await.unwrap_or_default();
    let data: Vec<Value> = mails
        .iter()
        .map(|mail_doc| format_mail_entry(&user, mail_doc))
        .collect();
    enc(&app, json!({ "status": "OK", "mail": data }))
}

async fn mail_read(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let mut user = require_user!(app, headers);
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return enc(&app, missing_info());
    };
    let Some(mail_id) = payload.get("mail_id").and_then(|value| value.as_str()) else {
        return enc(&app, missing_info());
    };
    if mail::get_mails(&app, &user)
        .await
        .unwrap_or_default()
        .iter()
        .all(|mail_doc| mail_doc.id != mail_id)
    {
        return enc(&app, json!({ "status": "failed" }));
    }
    let _ = mail::read_mail(&app, &mut user, mail_id).await;
    let mails = mail::get_mails(&app, &user).await.unwrap_or_default();
    let data: Vec<Value> = mails
        .iter()
        .map(|mail_doc| format_mail_entry(&user, mail_doc))
        .collect();
    enc(&app, json!({ "status": "OK", "mail": data }))
}

async fn mail_get_item(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let mut user = require_user!(app, headers);
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return enc(&app, missing_info());
    };
    let Some(mail_id) = payload.get("mail_id").and_then(|value| value.as_str()) else {
        return enc(&app, missing_info());
    };
    match mail::get_mail_items(&app, &user, mail_id).await {
        Ok(Some(_)) => {}
        _ => return enc(&app, json!({ "status": "failed" })),
    }
    let _ = mail::claim_mail(&app, &mut user, mail_id).await;
    enc(&app, json!({ "status": "OK" }))
}

async fn mail_set_favorite(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let mut user = require_user!(app, headers);
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return enc(&app, missing_info());
    };
    let Some(mail_id) = payload.get("mail_id").and_then(|value| value.as_str()) else {
        return enc(&app, missing_info());
    };
    if mail::get_mails(&app, &user)
        .await
        .unwrap_or_default()
        .iter()
        .all(|mail_doc| mail_doc.id != mail_id)
    {
        return enc(&app, json!({ "status": "failed" }));
    }
    let favorite = match payload.get("is_favorite").and_then(|value| value.as_bool()) {
        Some(value) => value,
        None => !user.mails_favorite.contains(&mail_id.to_string()),
    };
    let _ = user::set_mail_favorite(&app, &mut user, mail_id, favorite).await;
    enc(&app, json!({ "status": "OK", "is_favorite": favorite }))
}

async fn mail_delete(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    let mut user = require_user!(app, headers);
    let Some(payload) = decode_body(&app, &headers, &body) else {
        return enc(&app, missing_info());
    };
    let Some(mail_id) = payload.get("mail_id").and_then(|value| value.as_str()) else {
        return enc(&app, missing_info());
    };
    if mail::get_mails(&app, &user)
        .await
        .unwrap_or_default()
        .iter()
        .all(|mail_doc| mail_doc.id != mail_id)
    {
        return enc(&app, json!({ "status": "failed" }));
    }
    if user.mails_favorite.contains(&mail_id.to_string()) {
        return enc(&app, json!({ "status": "failed" }));
    }
    let _ = user::delete_mail(&app, &mut user, mail_id).await;
    enc(&app, json!({ "status": "OK" }))
}

async fn mail_delete_all(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let mut user = require_user!(app, headers);
    let mails = mail::get_mails(&app, &user).await.unwrap_or_default();
    let deletable: Vec<String> = mails
        .iter()
        .filter(|mail_doc| {
            user.mails_read.contains(&mail_doc.id)
                && user.mails_claimed.contains(&mail_doc.id)
                && !user.mails_favorite.contains(&mail_doc.id)
        })
        .map(|mail_doc| mail_doc.id.clone())
        .collect();
    let _ = user::delete_all_mails(&app, &mut user, &deletable).await;
    enc(&app, json!({ "status": "OK" }))
}

// ---------------------------------------------------------- /server/main05

const PHASE_CONFIG: [(i64, i64, i64, i64); 8] = [
    (1, -1, -1, -1),
    (5, -1, -2, -5),
    (20, -1, -2, -4),
    (100, -1, -5, -10),
    (100, 0, -2, -5),
    (200, 0, -2, -5),
    (500, 0, -2, -5),
    (999, 0, -1, -1),
];

async fn main05_config(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let _user = require_user!(app, headers);
    let data: Vec<Value> = PHASE_CONFIG
        .iter()
        .enumerate()
        .map(|(index, (hp, non_p, received, lost))| {
            json!({
                "id": format!("phase{:02}", index + 1),
                "player_hp": hp,
                "non_p_decrypted_damage": non_p,
                "received_damage": received,
                "lost_damage": lost,
            })
        })
        .collect();
    enc(&app, json!({ "status": "ok", "data": data }))
}

async fn main05_status(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let _user = require_user!(app, headers);
    enc(
        &app,
        json!({
            "status": "ok",
            "now_boss_hp": 0,
            "now_phase": PHASE_CONFIG.len(),
            "user_damaged": 0,
            "is_completed": false,
            "now_phase_boss_max_hp": 0,
            "can_attack": false,
        }),
    )
}

async fn main05_start(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let _user = require_user!(app, headers);
    enc(&app, json!({ "status": "failed", "reason": 0 }))
}