use serde_json::{json, Map, Value};

use crate::app::App;
use crate::error::AppResult;
use crate::models::{User, UserSave};

pub async fn get_save(app: &App, user: &User) -> AppResult<UserSave> {
    let save = app
        .store
        .find_one_and_update::<UserSave>(&json!({ "userId": user.id_ }), &json!({}), true)
        .await?;
    Ok(save.unwrap_or_else(|| UserSave {
        user_id: user.id_.clone(),
        ..Default::default()
    }))
}

pub async fn peek_save(app: &App, user: &User) -> AppResult<Option<UserSave>> {
    Ok(app
        .store
        .find_one::<UserSave>(&json!({ "userId": user.id_ }))
        .await?)
}

async fn handle_special_save_key(
    app: &App,
    user: &mut User,
    key: &str,
    value: &Value,
) -> AppResult<()> {
    if key == "/sp/storm_rage_mail" && util_number(value) == 1.0 {
        if let Err(error) =
            crate::services::mail::gameplay_send_stormy_rage_mail(app, user).await
        {
            tracing::error!(error = %error, "failed to send Stormy Rage mail");
        }
    }
    Ok(())
}

fn util_number(value: &Value) -> f64 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or(0.0),
        Value::String(text) => text.parse().unwrap_or(0.0),
        Value::Bool(flag) => {
            if *flag {
                1.0
            } else {
                0.0
            }
        }
        _ => 0.0,
    }
}

pub async fn set_save(app: &App, user: &mut User, key: &str, value: Value) -> AppResult<()> {
    app.store
        .find_one_and_update::<UserSave>(
            &json!({ "userId": user.id_ }),
            &json!({ "$set": { format!("data.{key}"): value.clone() } }),
            true,
        )
        .await?;
    handle_special_save_key(app, user, key, &value).await
}

pub async fn set_saves(app: &App, user: &mut User, map: &Map<String, Value>) -> AppResult<()> {
    let mut update = Map::new();
    for (key, value) in map {
        update.insert(format!("data.{key}"), value.clone());
    }
    app.store
        .find_one_and_update::<UserSave>(
            &json!({ "userId": user.id_ }),
            &json!({ "$set": Value::Object(update) }),
            true,
        )
        .await?;

    for (key, value) in map {
        handle_special_save_key(app, user, key, value).await?;
    }
    Ok(())
}