use chrono::Duration;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::app::App;
use crate::error::AppResult;
use crate::models::{Mail, MailLink, User, UserSave};
use crate::services::{user, user_save};
use crate::util::{self, iso};

const STORMY_RAGE_REWARDS: [(&str, &str); 2] = [
    ("background", "BGEverlastingRain"),
    ("title", "SDaizuMaruBothClear"),
];

pub fn is_client_visible(item: &Value) -> bool {
    matches!(
        item.get("type").and_then(|v| v.as_str()),
        Some("ac") | Some("dp") | Some("navi")
    )
}

#[derive(Deserialize)]
struct MailItem {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    count: i64,
    #[serde(default)]
    id: String,
}

pub async fn get_mails(app: &App, user: &User) -> AppResult<Vec<Mail>> {
    let now = iso(util::now());
    let filter = json!({
        "$and": [
            { "$or": [ { "expireAt": { "$exists": false } }, { "expireAt": { "$gt": now } } ] },
            { "$or": [ { "broadcast": true }, { "receipents": user.id_ } ] }
        ]
    });
    let mails = app.store.find::<Mail>(&filter, None).await?;

    let mut seen_story = std::collections::HashSet::new();
    Ok(mails
        .into_iter()
        .filter(|mail| {
            if user.mails_deleted.contains(&mail.id) {
                return false;
            }
            if mail.sender == "The Storm" && mail.title == "The Key" {
                if !seen_story.insert(format!("{}\u{0}{}", mail.sender, mail.title)) {
                    return false;
                }
            }
            true
        })
        .collect())
}

pub async fn get_unread_mails(app: &App, user: &User) -> AppResult<Vec<Mail>> {
    let mails = get_mails(app, user).await?;
    Ok(mails
        .into_iter()
        .filter(|mail| {
            !user.mails_read.contains(&mail.id) && !user.mails_favorite.contains(&mail.id)
        })
        .collect())
}

pub async fn get_mail_items(app: &App, user: &User, mail_id: &str) -> AppResult<Option<Vec<Value>>> {
    Ok(get_mails(app, user)
        .await?
        .into_iter()
        .find(|mail| mail.id == mail_id)
        .map(|mail| mail.items))
}

pub fn visible_mail_items(mail: &Mail) -> Vec<Value> {
    mail.items
        .iter()
        .filter(|item| is_client_visible(item))
        .cloned()
        .collect()
}

pub async fn grant_mail_items(app: &App, user: &mut User, items: &[Value]) -> AppResult<()> {
    for raw in items {
        let Ok(item) = serde_json::from_value::<MailItem>(raw.clone()) else {
            continue;
        };
        match item.kind.as_str() {
            "background" => {
                if !user.owned.backgrounds.iter().any(|owned| owned.id == item.id) {
                    user::add_owned_item(app, user, "backgrounds", &item.id, true).await?;
                }
            }
            "title" => {
                if !user.owned.titles.iter().any(|owned| owned.id == item.id) {
                    user::add_owned_item(app, user, "titles", &item.id, true).await?;
                }
            }
            "ac" | "dp" | "navi" => {
                user::add_economy(app, user, &item.kind, item.count).await?;
            }
            _ => {}
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn send_mail(
    app: &App,
    sender: &str,
    title: &str,
    content: &str,
    broadcast: bool,
    receipents: Vec<String>,
    expire_at: chrono::DateTime<chrono::Utc>,
    items: Vec<Value>,
    links: Vec<MailLink>,
) -> AppResult<Mail> {
    let mail = Mail {
        sender: sender.to_string(),
        receipents,
        broadcast,
        title: title.to_string(),
        content: content.to_string(),
        time: util::now(),
        expire_at,
        items,
        link: links,
        ..Default::default()
    };
    Ok(app.store.insert::<Mail>(mail).await?)
}

pub fn has_read_mail(user: &User, mail_id: &str) -> bool {
    user.mails_read.iter().any(|id| id == mail_id)
}

#[allow(dead_code)]
pub fn has_claimed_mail(user: &User, mail_id: &str) -> bool {
    user.mails_claimed.iter().any(|id| id == mail_id)
}

pub async fn read_mail(app: &App, user: &mut User, mail_id: &str) -> AppResult<Vec<Mail>> {
    if !user.mails_read.iter().any(|id| id == mail_id) {
        let updated = app
            .store
            .find_by_id_and_update::<User>(
                &user.id_,
                &json!({ "$addToSet": { "mailsRead": mail_id } }),
                false,
            )
            .await?;
        if let Some(updated) = updated {
            user.mails_read = updated.mails_read;
        }
    }

    claim_mail(app, user, mail_id).await?;

    let mails = get_mails(app, user).await?;
    Ok(mails
        .into_iter()
        .filter(|mail| !has_read_mail(user, &mail.id))
        .collect())
}

pub async fn claim_mail(app: &App, user: &mut User, mail_id: &str) -> AppResult<()> {
    let mail = get_mails(app, user)
        .await?
        .into_iter()
        .find(|mail| mail.id == mail_id);
    let Some(mail) = mail else {
        return Ok(());
    };

    if !user.mails_claimed.iter().any(|id| id == mail_id) {
        let updated = app
            .store
            .find_by_id_and_update::<User>(
                &user.id_,
                &json!({ "$addToSet": { "mailsClaimed": mail_id } }),
                false,
            )
            .await?;
        if let Some(updated) = updated {
            user.mails_claimed = updated.mails_claimed;
            grant_mail_items(app, user, &mail.items).await?;
        }
    }
    Ok(())
}

pub async fn ensure_stormy_rage_mail(
    app: &App,
    user: &mut User,
    existing_save: Option<UserSave>,
) -> AppResult<()> {
    let save = match existing_save {
        Some(save) => Some(save),
        None => user_save::peek_save(app, user).await?,
    };
    let should_send = save
        .and_then(|save| save.data.get("/sp/storm_rage_mail").cloned())
        .map(|value| match value {
            Value::Number(number) => number.as_f64().unwrap_or(0.0) == 1.0,
            Value::String(text) => text.parse::<f64>().unwrap_or(0.0) == 1.0,
            _ => false,
        })
        .unwrap_or(false);
    if should_send {
        if let Err(error) = gameplay_send_stormy_rage_mail(app, user).await {
            tracing::error!(error = %error, "failed to ensure Stormy Rage mail");
        }
    }
    Ok(())
}

pub fn stormy_rage_items() -> Vec<Value> {
    STORMY_RAGE_REWARDS
        .iter()
        .map(|(kind, id)| json!({ "type": kind, "count": 1, "id": id }))
        .collect()
}

pub async fn gameplay_send_stormy_rage_mail(app: &App, user: &mut User) -> AppResult<()> {
    let items = stormy_rage_items();
    grant_mail_items(app, user, &items).await?;

    let existing = app
        .store
        .find_one::<Mail>(&json!({
            "sender": "The Storm",
            "title": "The Key",
            "receipents": user.id_,
        }))
        .await?;

    if let Some(mail) = existing {
        if mail.items.is_empty() {
            app.store
                .find_one_and_update::<Mail>(
                    &json!({ "_id": mail.id_ }),
                    &json!({ "$set": { "items": items } }),
                    false,
                )
                .await?;
        }
        claim_mail(app, user, &mail.id).await?;
        return Ok(());
    }

    let mail = send_mail(
        app,
        "The Storm",
        "The Key",
        "Please save it properly.",
        false,
        vec![user.id_.clone()],
        util::now() + Duration::milliseconds(999_999_999),
        items,
        vec![],
    )
    .await?;
    claim_mail(app, user, &mail.id).await?;
    Ok(())
}