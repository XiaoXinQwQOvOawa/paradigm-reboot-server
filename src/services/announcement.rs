use serde_json::json;
use serde_json::Value;

use crate::app::App;
use crate::models::User;

pub fn announcements(app: &App, user: &User) -> Vec<Value> {
    app.data
        .announcements
        .iter()
        .map(|announcement| {
            json!({
                "anno_id": announcement.id,
                "anno_level": announcement.level,
                "content": announcement.content,
                "link": announcement.link.iter().map(|link| json!({
                    "addr": link.addr,
                    "text": link.text,
                })).collect::<Vec<_>>(),
                "send_time": announcement.send_time,
                "title": announcement.title,
                "update_time": announcement.update_time,
                "is_read": user.announcements_read.contains(&announcement.id),
            })
        })
        .collect()
}

pub fn max_unread_level(app: &App, user: &User) -> i64 {
    announcements(app, user)
        .iter()
        .filter(|announcement| {
            !announcement
                .get("is_read")
                .and_then(|value| value.as_bool())
                .unwrap_or(false)
        })
        .filter_map(|announcement| announcement.get("anno_level").and_then(|v| v.as_i64()))
        .max()
        .unwrap_or(0)
}