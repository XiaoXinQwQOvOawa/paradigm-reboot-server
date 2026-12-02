use chrono::{DateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::mysql::MySqlRow;

use crate::db::store::{row_bool, row_i64, row_json, row_text, row_time, Document, SqlValue};
use crate::util::utc_to_db;

pub fn epoch() -> DateTime<Utc> {
    Utc.timestamp_millis_opt(0).unwrap()
}

#[allow(dead_code)]
pub fn date_or(value: Option<DateTime<Utc>>, fallback: DateTime<Utc>) -> DateTime<Utc> {
    value.unwrap_or(fallback)
}

// ---------------------------------------------------------------- users

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct OwnedItem {
    #[serde(default)]
    pub id: String,
    #[serde(rename = "acquiredAt", default = "epoch")]
    pub acquired_at: DateTime<Utc>,
    #[serde(default)]
    pub new: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RankResult {
    #[serde(default)]
    pub id: String,
    #[serde(rename = "clearState", default)]
    pub clear_state: i64,
    #[serde(rename = "fcAdState", default)]
    pub fc_ad_state: i64,
    #[serde(rename = "totalScore", default)]
    pub total_score: i64,
    #[serde(rename = "passedStars", default)]
    pub passed_stars: i64,
    #[serde(rename = "maxViewChartCount", default)]
    pub max_view_chart_count: i64,
    #[serde(rename = "claimedRewards", default)]
    pub claimed_rewards: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Eco {
    #[serde(default)]
    pub ac: i64,
    #[serde(default)]
    pub dp: i64,
    #[serde(default)]
    pub navi: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Style {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub background: String,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            title: "NWelcomeBack".into(),
            background: "BGDefault".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Owned {
    #[serde(default)]
    pub titles: Vec<OwnedItem>,
    #[serde(default)]
    pub backgrounds: Vec<OwnedItem>,
    #[serde(default)]
    pub purchases: Vec<OwnedItem>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct User {
    #[serde(rename = "_id", default)]
    pub id_: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub username: String,
    #[serde(rename = "usernameCode", default)]
    pub username_code: i64,
    #[serde(rename = "hasSetUsername", default = "default_true")]
    pub has_set_username: bool,
    #[serde(default)]
    pub email: String,
    #[serde(rename = "passwordHash", default)]
    pub password_hash: String,
    #[serde(default)]
    pub rating: i64,
    #[serde(rename = "battleRating", default)]
    pub battle_rating: i64,
    #[serde(default)]
    pub eco: Eco,
    #[serde(default)]
    pub style: Style,
    #[serde(default)]
    pub owned: Owned,
    #[serde(rename = "mailsRead", default)]
    pub mails_read: Vec<String>,
    #[serde(rename = "mailsClaimed", default)]
    pub mails_claimed: Vec<String>,
    #[serde(rename = "mailsFavorite", default)]
    pub mails_favorite: Vec<String>,
    #[serde(rename = "mailsDeleted", default)]
    pub mails_deleted: Vec<String>,
    #[serde(rename = "announcementsRead", default)]
    pub announcements_read: Vec<String>,
    #[serde(rename = "battleBanned", default)]
    pub battle_banned: bool,
    #[serde(rename = "battleBanUntil", default = "epoch")]
    pub battle_ban_until: DateTime<Utc>,
    #[serde(rename = "currentRankSession", default)]
    pub current_rank_session: String,
    #[serde(rename = "ranksResult", default)]
    pub ranks_result: Vec<RankResult>,
    #[serde(rename = "maxClearedCommonChallenge", default)]
    pub max_cleared_common_challenge: i64,
    #[serde(rename = "prdOnline", default)]
    pub prd_online: bool,
    #[serde(rename = "prdOnlineTime", default = "negative_one")]
    pub prd_online_time: i64,
    #[serde(rename = "createdAt", default = "epoch")]
    pub created_at: DateTime<Utc>,
    #[serde(rename = "updatedAt", default = "epoch")]
    pub updated_at: DateTime<Utc>,
}

fn default_true() -> bool {
    true
}

fn negative_one() -> i64 {
    -1
}

impl Default for User {
    fn default() -> Self {
        Self {
            id_: String::new(),
            id: None,
            username: String::new(),
            username_code: 0,
            has_set_username: true,
            email: String::new(),
            password_hash: String::new(),
            rating: 0,
            battle_rating: 0,
            eco: Eco::default(),
            style: Style::default(),
            owned: Owned {
                titles: vec![],
                backgrounds: vec![OwnedItem {
                    id: "BGDefault".into(),
                    acquired_at: Utc::now(),
                    new: false,
                }],
                purchases: vec![],
            },
            mails_read: vec![],
            mails_claimed: vec![],
            mails_favorite: vec![],
            mails_deleted: vec![],
            announcements_read: vec![],
            battle_banned: false,
            battle_ban_until: epoch(),
            current_rank_session: String::new(),
            ranks_result: vec![],
            max_cleared_common_challenge: 0,
            prd_online: false,
            prd_online_time: -1,
            created_at: epoch(),
            updated_at: epoch(),
        }
    }
}

impl Document for User {
    fn table() -> &'static str {
        "users"
    }
    fn columns() -> &'static [&'static str] {
        &[
            "id",
            "email",
            "username",
            "username_code",
            "rating",
            "battle_rating",
            "data",
            "created_at",
            "updated_at",
        ]
    }
    fn sql_columns() -> &'static [(&'static str, &'static str)] {
        &[
            ("_id", "id"),
            ("email", "email"),
            ("username", "username"),
            ("usernameCode", "username_code"),
            ("rating", "rating"),
            ("battleRating", "battle_rating"),
        ]
    }
    fn time_columns() -> &'static [&'static str] {
        &["created_at", "updated_at"]
    }
    fn from_row(row: &MySqlRow) -> Result<Self, sqlx::Error> {
        let parsed: User = row_json(row, "data")
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default();
        let mut doc = parsed;
        doc.id_ = row_text(row, "id").unwrap_or_default();
        doc.id = Some(doc.id_.clone());
        doc.email = row_text(row, "email").unwrap_or(doc.email);
        doc.username = row_text(row, "username").unwrap_or(doc.username);
        doc.username_code = row_i64(row, "username_code").unwrap_or(doc.username_code);
        doc.rating = row_i64(row, "rating").unwrap_or(doc.rating);
        doc.battle_rating = row_i64(row, "battle_rating").unwrap_or(doc.battle_rating);
        if let Some(value) = row_time(row, "created_at") {
            doc.created_at = value;
        }
        if let Some(value) = row_time(row, "updated_at") {
            doc.updated_at = value;
        }
        if doc.battle_ban_until.timestamp_millis() < 0 {
            doc.battle_ban_until = epoch();
        }
        Ok(doc)
    }
    fn column_values(&self) -> Vec<SqlValue> {
        vec![
            SqlValue::Text(self.id_.clone()),
            SqlValue::Text(self.email.clone()),
            SqlValue::Text(self.username.clone()),
            SqlValue::Int(self.username_code),
            SqlValue::Int(self.rating),
            SqlValue::Int(self.battle_rating),
            SqlValue::Json(serde_json::to_value(self).unwrap_or(Value::Null)),
            SqlValue::Time(utc_to_db(self.created_at)),
            SqlValue::Time(utc_to_db(self.updated_at)),
        ]
    }
}

// ---------------------------------------------------------------- user_saves

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct UserSave {
    #[serde(rename = "_id", default)]
    pub id_: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(rename = "userId", default)]
    pub user_id: String,
    #[serde(default)]
    pub data: Map<String, Value>,
    #[serde(rename = "createdAt", default = "epoch")]
    pub created_at: DateTime<Utc>,
    #[serde(rename = "updatedAt", default = "epoch")]
    pub updated_at: DateTime<Utc>,
}

impl Document for UserSave {
    fn table() -> &'static str {
        "user_saves"
    }
    fn columns() -> &'static [&'static str] {
        &["id", "user_id", "data", "created_at", "updated_at"]
    }
    fn sql_columns() -> &'static [(&'static str, &'static str)] {
        &[("_id", "id"), ("userId", "user_id")]
    }
    fn literal_data_prefix() -> Option<&'static str> {
        Some("data.")
    }
    fn time_columns() -> &'static [&'static str] {
        &["created_at", "updated_at"]
    }
    fn upsert_defaults(filter: &Value) -> Self {
        Self {
            user_id: filter
                .get("userId")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            ..Self::default()
        }
    }
    fn normalize(&mut self) {
        if self.id_.is_empty() {
            self.id_ = crate::util::new_id();
        }
        self.id = Some(self.id_.clone());
    }
    fn from_row(row: &MySqlRow) -> Result<Self, sqlx::Error> {
        let data = row_json(row, "data").and_then(|value| value.as_object().cloned());
        let mut doc = Self::default();
        doc.id_ = row_text(row, "id").unwrap_or_default();
        doc.id = Some(doc.id_.clone());
        doc.user_id = row_text(row, "user_id").unwrap_or_default();
        doc.data = data.unwrap_or_default();
        if let Some(value) = row_time(row, "created_at") {
            doc.created_at = value;
        }
        if let Some(value) = row_time(row, "updated_at") {
            doc.updated_at = value;
        }
        Ok(doc)
    }
    fn column_values(&self) -> Vec<SqlValue> {
        vec![
            SqlValue::Text(self.id_.clone()),
            SqlValue::Text(self.user_id.clone()),
            SqlValue::Json(Value::Object(self.data.clone())),
            SqlValue::Time(utc_to_db(self.created_at)),
            SqlValue::Time(utc_to_db(self.updated_at)),
        ]
    }
}

// ---------------------------------------------------------------- play_results

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct PlayStats {
    #[serde(default)]
    pub decrypted: i64,
    #[serde(rename = "decrypted_plus", default)]
    pub decrypted_plus: i64,
    #[serde(default)]
    pub received: i64,
    #[serde(default)]
    pub lost: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PlayResult {
    #[serde(rename = "_id", default)]
    pub id_: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(rename = "userId", default)]
    pub user_id: String,
    #[serde(rename = "chartId", default)]
    pub chart_id: String,
    #[serde(default)]
    pub score: i64,
    #[serde(default)]
    pub grade: i64,
    #[serde(default)]
    pub combo: i64,
    #[serde(rename = "maxCombo", default)]
    pub max_combo: i64,
    #[serde(default)]
    pub rating: i64,
    #[serde(default)]
    pub stats: PlayStats,
    #[serde(rename = "createdAt", default = "epoch")]
    pub created_at: DateTime<Utc>,
    #[serde(rename = "updatedAt", default = "epoch")]
    pub updated_at: DateTime<Utc>,
}

impl Default for PlayResult {
    fn default() -> Self {
        Self {
            id_: String::new(),
            id: None,
            user_id: String::new(),
            chart_id: String::new(),
            score: 0,
            grade: 0,
            combo: 0,
            max_combo: 0,
            rating: 0,
            stats: PlayStats::default(),
            created_at: epoch(),
            updated_at: epoch(),
        }
    }
}

impl Document for PlayResult {
    fn table() -> &'static str {
        "play_results"
    }
    fn columns() -> &'static [&'static str] {
        &[
            "id",
            "user_id",
            "chart_id",
            "score",
            "rating",
            "data",
            "created_at",
            "updated_at",
        ]
    }
    fn sql_columns() -> &'static [(&'static str, &'static str)] {
        &[
            ("_id", "id"),
            ("userId", "user_id"),
            ("chartId", "chart_id"),
            ("score", "score"),
            ("rating", "rating"),
        ]
    }
    fn time_columns() -> &'static [&'static str] {
        &["created_at", "updated_at"]
    }
    fn from_row(row: &MySqlRow) -> Result<Self, sqlx::Error> {
        let parsed: PlayResult = row_json(row, "data")
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default();
        let mut doc = parsed;
        doc.id_ = row_text(row, "id").unwrap_or_default();
        doc.id = Some(doc.id_.clone());
        doc.user_id = row_text(row, "user_id").unwrap_or(doc.user_id);
        doc.chart_id = row_text(row, "chart_id").unwrap_or(doc.chart_id);
        doc.score = row_i64(row, "score").unwrap_or(doc.score);
        doc.rating = row_i64(row, "rating").unwrap_or(doc.rating);
        if let Some(value) = row_time(row, "created_at") {
            doc.created_at = value;
        }
        if let Some(value) = row_time(row, "updated_at") {
            doc.updated_at = value;
        }
        Ok(doc)
    }
    fn column_values(&self) -> Vec<SqlValue> {
        vec![
            SqlValue::Text(self.id_.clone()),
            SqlValue::Text(self.user_id.clone()),
            SqlValue::Text(self.chart_id.clone()),
            SqlValue::Int(self.score),
            SqlValue::Int(self.rating),
            SqlValue::Json(serde_json::to_value(self).unwrap_or(Value::Null)),
            SqlValue::Time(utc_to_db(self.created_at)),
            SqlValue::Time(utc_to_db(self.updated_at)),
        ]
    }
}

// ---------------------------------------------------------------- mails

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct MailLink {
    #[serde(default)]
    pub addr: String,
    #[serde(default)]
    pub text: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Mail {
    #[serde(rename = "_id", default)]
    pub id_: String,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub sender: String,
    #[serde(default)]
    pub receipents: Vec<String>,
    #[serde(default)]
    pub broadcast: bool,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub content: String,
    #[serde(default = "epoch")]
    pub time: DateTime<Utc>,
    #[serde(rename = "expireAt", default = "epoch")]
    pub expire_at: DateTime<Utc>,
    #[serde(default)]
    pub items: Vec<Value>,
    #[serde(default)]
    pub link: Vec<MailLink>,
    #[serde(rename = "createdAt", default = "epoch")]
    pub created_at: DateTime<Utc>,
    #[serde(rename = "updatedAt", default = "epoch")]
    pub updated_at: DateTime<Utc>,
}

impl Default for Mail {
    fn default() -> Self {
        Self {
            id_: String::new(),
            id: String::new(),
            sender: String::new(),
            receipents: vec![],
            broadcast: false,
            title: String::new(),
            content: String::new(),
            time: epoch(),
            expire_at: epoch(),
            items: vec![],
            link: vec![],
            created_at: epoch(),
            updated_at: epoch(),
        }
    }
}

impl Document for Mail {
    fn table() -> &'static str {
        "mails"
    }
    fn columns() -> &'static [&'static str] {
        &[
            "id",
            "sender",
            "broadcast",
            "expire_at",
            "data",
            "created_at",
            "updated_at",
        ]
    }
    fn sql_columns() -> &'static [(&'static str, &'static str)] {
        &[
            ("_id", "id"),
            ("sender", "sender"),
            ("broadcast", "broadcast"),
            ("expireAt", "expire_at"),
        ]
    }
    fn time_columns() -> &'static [&'static str] {
        &["expire_at", "created_at", "updated_at"]
    }
    fn normalize(&mut self) {
        if self.id.is_empty() {
            self.id = self.id_.clone();
        } else if self.id_.is_empty() {
            self.id_ = self.id.clone();
        }
    }
    fn from_row(row: &MySqlRow) -> Result<Self, sqlx::Error> {
        let parsed: Mail = row_json(row, "data")
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default();
        let mut doc = parsed;
        doc.id_ = row_text(row, "id").unwrap_or_default();
        doc.id = doc.id_.clone();
        doc.sender = row_text(row, "sender").unwrap_or(doc.sender);
        doc.broadcast = row_bool(row, "broadcast").unwrap_or(doc.broadcast);
        if let Some(value) = row_time(row, "expire_at") {
            doc.expire_at = value;
        }
        if let Some(value) = row_time(row, "created_at") {
            doc.created_at = value;
        }
        if let Some(value) = row_time(row, "updated_at") {
            doc.updated_at = value;
        }
        Ok(doc)
    }
    fn column_values(&self) -> Vec<SqlValue> {
        vec![
            SqlValue::Text(self.id_.clone()),
            SqlValue::Text(self.sender.clone()),
            SqlValue::Int(if self.broadcast { 1 } else { 0 }),
            if self.expire_at.timestamp_millis() == 0 {
                SqlValue::Null
            } else {
                SqlValue::Time(utc_to_db(self.expire_at))
            },
            SqlValue::Json(serde_json::to_value(self).unwrap_or(Value::Null)),
            SqlValue::Time(utc_to_db(self.created_at)),
            SqlValue::Time(utc_to_db(self.updated_at)),
        ]
    }
}

// ---------------------------------------------------------------- verifies

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Verify {
    #[serde(rename = "_id", default)]
    pub id_: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub email: String,
    #[serde(rename = "createdAt", default = "epoch")]
    pub created_at: DateTime<Utc>,
    #[serde(rename = "updatedAt", default = "epoch")]
    pub updated_at: DateTime<Utc>,
}

impl Document for Verify {
    fn table() -> &'static str {
        "verifies"
    }
    fn columns() -> &'static [&'static str] {
        &["id", "email", "code", "data", "created_at", "updated_at"]
    }
    fn sql_columns() -> &'static [(&'static str, &'static str)] {
        &[("_id", "id"), ("email", "email"), ("code", "code")]
    }
    fn time_columns() -> &'static [&'static str] {
        &["created_at", "updated_at"]
    }
    fn from_row(row: &MySqlRow) -> Result<Self, sqlx::Error> {
        let parsed: Verify = row_json(row, "data")
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default();
        let mut doc = parsed;
        doc.id_ = row_text(row, "id").unwrap_or_default();
        doc.id = Some(doc.id_.clone());
        doc.email = row_text(row, "email").unwrap_or(doc.email);
        doc.code = row_text(row, "code").unwrap_or(doc.code);
        if let Some(value) = row_time(row, "created_at") {
            doc.created_at = value;
        }
        if let Some(value) = row_time(row, "updated_at") {
            doc.updated_at = value;
        }
        Ok(doc)
    }
    fn column_values(&self) -> Vec<SqlValue> {
        vec![
            SqlValue::Text(self.id_.clone()),
            SqlValue::Text(self.email.clone()),
            SqlValue::Text(self.code.clone()),
            SqlValue::Json(serde_json::to_value(self).unwrap_or(Value::Null)),
            SqlValue::Time(utc_to_db(self.created_at)),
            SqlValue::Time(utc_to_db(self.updated_at)),
        ]
    }
}

// ---------------------------------------------------------------- rank_plays

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct RankPlay {
    #[serde(rename = "_id", default)]
    pub id_: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(rename = "userId", default)]
    pub user_id: String,
    #[serde(rename = "rankId", default)]
    pub rank_id: String,
    #[serde(default)]
    pub score: i64,
    #[serde(rename = "resultIds", default)]
    pub result_ids: Vec<String>,
    #[serde(rename = "createdAt", default = "epoch")]
    pub created_at: DateTime<Utc>,
    #[serde(rename = "updatedAt", default = "epoch")]
    pub updated_at: DateTime<Utc>,
}

impl Document for RankPlay {
    fn table() -> &'static str {
        "rank_plays"
    }
    fn columns() -> &'static [&'static str] {
        &[
            "id",
            "user_id",
            "rank_id",
            "score",
            "data",
            "created_at",
            "updated_at",
        ]
    }
    fn sql_columns() -> &'static [(&'static str, &'static str)] {
        &[
            ("_id", "id"),
            ("userId", "user_id"),
            ("rankId", "rank_id"),
            ("score", "score"),
        ]
    }
    fn time_columns() -> &'static [&'static str] {
        &["created_at", "updated_at"]
    }
    fn from_row(row: &MySqlRow) -> Result<Self, sqlx::Error> {
        let parsed: RankPlay = row_json(row, "data")
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default();
        let mut doc = parsed;
        doc.id_ = row_text(row, "id").unwrap_or_default();
        doc.id = Some(doc.id_.clone());
        doc.user_id = row_text(row, "user_id").unwrap_or(doc.user_id);
        doc.rank_id = row_text(row, "rank_id").unwrap_or(doc.rank_id);
        doc.score = row_i64(row, "score").unwrap_or(doc.score);
        if let Some(value) = row_time(row, "created_at") {
            doc.created_at = value;
        }
        if let Some(value) = row_time(row, "updated_at") {
            doc.updated_at = value;
        }
        Ok(doc)
    }
    fn column_values(&self) -> Vec<SqlValue> {
        vec![
            SqlValue::Text(self.id_.clone()),
            SqlValue::Text(self.user_id.clone()),
            SqlValue::Text(self.rank_id.clone()),
            SqlValue::Int(self.score),
            SqlValue::Json(serde_json::to_value(self).unwrap_or(Value::Null)),
            SqlValue::Time(utc_to_db(self.created_at)),
            SqlValue::Time(utc_to_db(self.updated_at)),
        ]
    }
}

// ---------------------------------------------------------------- battle_participations

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct BattleParticipation {
    #[serde(rename = "_id", default)]
    pub id_: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(rename = "userId", default)]
    pub user_id: String,
    #[serde(rename = "roomId", default)]
    pub room_id: String,
    #[serde(rename = "opponentId", default)]
    pub opponent_id: String,
    #[serde(rename = "reportedAt", default)]
    pub reported_at: Option<DateTime<Utc>>,
    #[serde(rename = "createdAt", default = "epoch")]
    pub created_at: DateTime<Utc>,
    #[serde(rename = "updatedAt", default = "epoch")]
    pub updated_at: DateTime<Utc>,
}

impl Default for BattleParticipation {
    fn default() -> Self {
        Self {
            id_: String::new(),
            id: None,
            user_id: String::new(),
            room_id: String::new(),
            opponent_id: String::new(),
            reported_at: None,
            created_at: epoch(),
            updated_at: epoch(),
        }
    }
}

impl Document for BattleParticipation {
    fn table() -> &'static str {
        "battle_participations"
    }
    fn columns() -> &'static [&'static str] {
        &[
            "id",
            "user_id",
            "room_id",
            "opponent_id",
            "reported_at",
            "data",
            "created_at",
            "updated_at",
        ]
    }
    fn sql_columns() -> &'static [(&'static str, &'static str)] {
        &[
            ("_id", "id"),
            ("userId", "user_id"),
            ("roomId", "room_id"),
            ("opponentId", "opponent_id"),
            ("reportedAt", "reported_at"),
        ]
    }
    fn time_columns() -> &'static [&'static str] {
        &["reported_at", "created_at", "updated_at"]
    }
    fn upsert_defaults(filter: &Value) -> Self {
        Self {
            user_id: filter
                .get("userId")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            room_id: filter
                .get("roomId")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            opponent_id: String::new(),
            reported_at: None,
            ..Self::default()
        }
    }
    fn from_row(row: &MySqlRow) -> Result<Self, sqlx::Error> {
        let parsed: BattleParticipation = row_json(row, "data")
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default();
        let mut doc = parsed;
        doc.id_ = row_text(row, "id").unwrap_or_default();
        doc.id = Some(doc.id_.clone());
        doc.user_id = row_text(row, "user_id").unwrap_or(doc.user_id);
        doc.room_id = row_text(row, "room_id").unwrap_or(doc.room_id);
        doc.opponent_id = row_text(row, "opponent_id").unwrap_or(doc.opponent_id);
        if let Some(value) = row_time(row, "reported_at") {
            doc.reported_at = Some(value);
        }
        if let Some(value) = row_time(row, "created_at") {
            doc.created_at = value;
        }
        if let Some(value) = row_time(row, "updated_at") {
            doc.updated_at = value;
        }
        Ok(doc)
    }
    fn column_values(&self) -> Vec<SqlValue> {
        vec![
            SqlValue::Text(self.id_.clone()),
            SqlValue::Text(self.user_id.clone()),
            SqlValue::Text(self.room_id.clone()),
            SqlValue::Text(self.opponent_id.clone()),
            match self.reported_at {
                Some(value) => SqlValue::Time(utc_to_db(value)),
                None => SqlValue::Null,
            },
            SqlValue::Json(serde_json::to_value(self).unwrap_or(Value::Null)),
            SqlValue::Time(utc_to_db(self.created_at)),
            SqlValue::Time(utc_to_db(self.updated_at)),
        ]
    }
}