use serde_json::json;

use crate::app::App;
use crate::error::AppResult;
use crate::models::{Eco, OwnedItem, RankResult, User, Verify};
use crate::util::{self, iso};

pub async fn next_username_code(app: &App) -> AppResult<i64> {
    let row = sqlx::query(
        "SELECT AUTO_INCREMENT AS next_code FROM information_schema.TABLES \
         WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'users'",
    )
    .fetch_optional(&app.pool)
    .await?;
    if let Some(row) = row {
        if let Some(value) = crate::db::store::row_i64(&row, "next_code") {
            if value > 0 {
                return Ok(value);
            }
        }
    }
    let row = sqlx::query("SELECT COALESCE(MAX(username_code), 0) + 1 AS next_code FROM users")
        .fetch_one(&app.pool)
        .await?;
    Ok(crate::db::store::row_i64(&row, "next_code").unwrap_or(1).max(1))
}

pub async fn create_user(app: &App, email: &str, password: &str) -> AppResult<User> {
    let password_hash = crate::services::auth::hash_password(password);

    for attempt in 0..5 {
        let code = next_username_code(app).await?;
        let mut user = User::default();
        user.username = String::new();
        user.username_code = code;
        user.has_set_username = false;
        user.email = email.to_string();
        user.password_hash = password_hash.clone();
        user.eco = Eco {
            ac: app.config.config_default_ac,
            dp: app.config.config_default_dp,
            navi: app.config.config_default_navi,
        };

        match app.store.insert::<User>(user).await {
            Ok(created) => return Ok(created),
            Err(error) => {
                let duplicate = match &error {
                    sqlx::Error::Database(database) => {
                        database.code().as_deref() == Some("1062")
                            && database.message().contains("uq_users_username_code")
                    }
                    _ => false,
                };
                if !duplicate || attempt == 4 {
                    return Err(error.into());
                }
            }
        }
    }

    Err(crate::error::AppError::Msg(
        "Failed to allocate a username code".into(),
    ))
}

pub async fn set_initial_username(app: &App, user: &mut User, username: &str) -> AppResult<()> {
    let updated = app
        .store
        .find_by_id_and_update::<User>(
            &user.id_,
            &json!({ "$set": { "username": username, "hasSetUsername": true } }),
            false,
        )
        .await?;
    if let Some(updated) = updated {
        *user = updated;
    }
    Ok(())
}

pub async fn find_by_email(app: &App, email: &str) -> AppResult<Option<User>> {
    Ok(app
        .store
        .find_one::<User>(&json!({ "email": email }))
        .await?)
}

pub async fn find_by_name_and_code(
    app: &App,
    username: &str,
    username_code: i64,
) -> AppResult<Option<User>> {
    Ok(app
        .store
        .find_one::<User>(&json!({ "username": username, "usernameCode": username_code }))
        .await?)
}

pub async fn find_by_id(app: &App, id: &str) -> AppResult<Option<User>> {
    Ok(app.store.find_by_id::<User>(id).await?)
}

pub async fn delete_user(app: &App, id: &str) -> AppResult<()> {
    let Some(user) = app.store.find_by_id::<User>(id).await? else {
        return Ok(());
    };
    app.store.delete_many::<Verify>(&json!({ "userId": id })).await?;
    app.store.delete_one::<User>(&json!({ "_id": user.id_ })).await?;
    Ok(())
}

pub async fn add_economy(
    app: &App,
    user: &mut User,
    eco_type: &str,
    amount: i64,
) -> AppResult<()> {
    if !matches!(eco_type, "ac" | "dp" | "navi") {
        return Ok(());
    }
    let updated = app
        .store
        .find_by_id_and_update::<User>(
            &user.id_,
            &json!({ "$inc": { format!("eco.{eco_type}"): amount } }),
            false,
        )
        .await?;
    if let Some(updated) = updated {
        user.eco = updated.eco;
    }
    Ok(())
}

pub async fn add_owned_item(
    app: &App,
    user: &mut User,
    item_type: &str,
    item_id: &str,
    is_new: bool,
) -> AppResult<()> {
    let existing = match item_type {
        "titles" => &user.owned.titles,
        "backgrounds" => &user.owned.backgrounds,
        "purchases" => &user.owned.purchases,
        _ => return Ok(()),
    };
    if existing.iter().any(|item| item.id == item_id) {
        return Ok(());
    }

    let updated = app
        .store
        .find_by_id_and_update::<User>(
            &user.id_,
            &json!({
                "$push": {
                    format!("owned.{item_type}"): {
                        "id": item_id,
                        "acquiredAt": iso(util::now()),
                        "new": is_new,
                    }
                }
            }),
            false,
        )
        .await?;
    if let Some(updated) = updated {
        user.owned = updated.owned;
    }
    Ok(())
}

pub async fn set_has_read_owned_item(
    app: &App,
    user: &mut User,
    item_type: &str,
    item_id: &str,
) -> AppResult<()> {
    let modified = app
        .store
        .update_one_with_options::<User>(
            &json!({ "_id": user.id_, format!("owned.{item_type}.id"): item_id }),
            &json!({ "$set": { format!("owned.{item_type}.$[item].new"): false } }),
            &[json!({ "item.id": item_id })],
        )
        .await?;

    if modified > 0 {
        let items = match item_type {
            "titles" => &mut user.owned.titles,
            "backgrounds" => &mut user.owned.backgrounds,
            "purchases" => &mut user.owned.purchases,
            _ => return Ok(()),
        };
        for item in items {
            if item.id == item_id {
                item.new = false;
            }
        }
    }
    Ok(())
}

pub async fn change_style(
    app: &App,
    user: &mut User,
    style_type: &str,
    id: &str,
) -> AppResult<()> {
    let updated = app
        .store
        .find_by_id_and_update::<User>(
            &user.id_,
            &json!({ "$set": { format!("style.{style_type}"): id } }),
            false,
        )
        .await?;
    if let Some(updated) = updated {
        user.style = updated.style;
    }
    Ok(())
}

pub async fn change_username(
    app: &App,
    user: &mut User,
    username: &str,
    username_code: i64,
) -> AppResult<()> {
    let updated = app
        .store
        .find_by_id_and_update::<User>(
            &user.id_,
            &json!({ "$set": { "username": username, "usernameCode": username_code } }),
            false,
        )
        .await?;
    if let Some(updated) = updated {
        user.username = updated.username;
        user.username_code = updated.username_code;
    }
    Ok(())
}

pub async fn set_mail_favorite(
    app: &App,
    user: &mut User,
    mail_id: &str,
    favorite: bool,
) -> AppResult<()> {
    let update = if favorite {
        json!({ "$addToSet": { "mailsFavorite": mail_id, "mailsRead": mail_id } })
    } else {
        json!({ "$pull": { "mailsFavorite": mail_id } })
    };
    let updated = app
        .store
        .find_by_id_and_update::<User>(&user.id_, &update, false)
        .await?;
    if let Some(updated) = updated {
        user.mails_favorite = updated.mails_favorite;
        user.mails_read = updated.mails_read;
    }
    Ok(())
}

pub async fn delete_mail(app: &App, user: &mut User, mail_id: &str) -> AppResult<()> {
    let updated = app
        .store
        .find_by_id_and_update::<User>(
            &user.id_,
            &json!({ "$addToSet": { "mailsDeleted": mail_id } }),
            false,
        )
        .await?;
    if let Some(updated) = updated {
        user.mails_deleted = updated.mails_deleted;
    }
    Ok(())
}

pub async fn delete_all_mails(app: &App, user: &mut User, mail_ids: &[String]) -> AppResult<()> {
    if mail_ids.is_empty() {
        return Ok(());
    }
    let updated = app
        .store
        .find_by_id_and_update::<User>(
            &user.id_,
            &json!({ "$addToSet": { "mailsDeleted": { "$each": mail_ids } } }),
            false,
        )
        .await?;
    if let Some(updated) = updated {
        user.mails_deleted = updated.mails_deleted;
    }
    Ok(())
}

pub async fn read_announcement(app: &App, user: &mut User, anno_id: &str) -> AppResult<()> {
    let updated = app
        .store
        .find_by_id_and_update::<User>(
            &user.id_,
            &json!({ "$addToSet": { "announcementsRead": anno_id } }),
            false,
        )
        .await?;
    if let Some(updated) = updated {
        user.announcements_read = updated.announcements_read;
    }
    Ok(())
}

pub async fn change_password(app: &App, user: &mut User, password: &str) -> AppResult<()> {
    let hashed = crate::services::auth::hash_password(password);
    let updated = app
        .store
        .find_by_id_and_update::<User>(
            &user.id_,
            &json!({ "$set": { "passwordHash": hashed } }),
            false,
        )
        .await?;
    if let Some(updated) = updated {
        user.password_hash = updated.password_hash;
    }
    Ok(())
}

pub async fn set_rank_session(app: &App, user: &mut User, session_id: &str) -> AppResult<()> {
    let updated = app
        .store
        .find_by_id_and_update::<User>(
            &user.id_,
            &json!({ "$set": { "currentRankSession": session_id } }),
            false,
        )
        .await?;
    if let Some(updated) = updated {
        user.current_rank_session = updated.current_rank_session;
    }
    Ok(())
}

pub fn find_rank_result_by_id<'a>(user: &'a User, rank_id: &str) -> Option<&'a RankResult> {
    user.ranks_result.iter().find(|item| item.id == rank_id)
}

#[allow(clippy::too_many_arguments)]
pub async fn set_rank_result(
    app: &App,
    user: &mut User,
    rank_id: &str,
    total_score: i64,
    clear_state: i64,
    fc_ad_state: i64,
    passed_stars: i64,
    max_view_chart_count: i64,
    claimed_rewards: Vec<String>,
) -> AppResult<()> {
    let modified = app
        .store
        .update_one::<User>(
            &json!({ "_id": user.id_, "ranksResult.id": rank_id }),
            &json!({
                "$set": {
                    "ranksResult.$.totalScore": total_score,
                    "ranksResult.$.clearState": clear_state,
                    "ranksResult.$.fcAdState": fc_ad_state,
                    "ranksResult.$.passedStars": passed_stars,
                    "ranksResult.$.maxViewChartCount": max_view_chart_count,
                    "ranksResult.$.claimedRewards": claimed_rewards,
                }
            }),
        )
        .await?;

    if modified == 0 {
        let updated = app
            .store
            .find_by_id_and_update::<User>(
                &user.id_,
                &json!({
                    "$push": {
                        "ranksResult": {
                            "id": rank_id,
                            "totalScore": total_score,
                            "clearState": clear_state,
                            "fcAdState": fc_ad_state,
                            "passedStars": passed_stars,
                            "maxViewChartCount": max_view_chart_count,
                            "claimedRewards": claimed_rewards,
                        }
                    }
                }),
                false,
            )
            .await?;
        if let Some(updated) = updated {
            user.ranks_result = updated.ranks_result;
        }
    } else if let Some(result) = user.ranks_result.iter_mut().find(|item| item.id == rank_id) {
        result.total_score = total_score;
        result.clear_state = clear_state;
        result.fc_ad_state = fc_ad_state;
        result.passed_stars = passed_stars;
        result.max_view_chart_count = max_view_chart_count;
        result.claimed_rewards = claimed_rewards;
    }
    Ok(())
}

pub async fn update_max_cleared_common_challenge(
    app: &App,
    user: &mut User,
    max_cleared: i64,
) -> AppResult<()> {
    let updated = app
        .store
        .find_by_id_and_update::<User>(
            &user.id_,
            &json!({ "$set": { "maxClearedCommonChallenge": max_cleared } }),
            false,
        )
        .await?;
    if let Some(updated) = updated {
        user.max_cleared_common_challenge = updated.max_cleared_common_challenge;
    }
    Ok(())
}

#[allow(dead_code)]
pub fn owned_item(id: &str, is_new: bool) -> OwnedItem {
    OwnedItem {
        id: id.to_string(),
        acquired_at: util::now(),
        new: is_new,
    }
}