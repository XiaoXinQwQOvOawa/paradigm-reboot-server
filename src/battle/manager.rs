use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use serde_json::{json, Value};
use tokio::sync::mpsc;

use crate::app::App;
use crate::battle::types::{grade_from_score, judge_details, normalize_chart_id};
use crate::models::{BattleParticipation, PlayResult};
use crate::services::play;
use crate::util;

#[derive(Clone, Debug)]
pub struct StyleInfo {
    pub skin: String,
    pub bg: String,
    pub title: String,
}

#[derive(Debug)]
pub enum OutMsg {
    Json(Value),
    Close,
}

#[derive(Clone)]
pub struct PlayerHandle {
    pub id: String,
    pub username: String,
    pub username_mask: String,
    pub level: Arc<AtomicI64>,
    pub rating: i64,
    pub battle_rating: i64,
    pub is_prd_online: AtomicBoolWrap,
    pub is_hidden_info: AtomicBoolWrap,
    pub is_hidden_rating: AtomicBoolWrap,
    pub last_seen: Arc<AtomicI64>,
    pub style: StyleInfo,
    pub tx: mpsc::UnboundedSender<OutMsg>,
}

#[derive(Clone)]
pub struct AtomicBoolWrap(pub Arc<AtomicBool>);

impl AtomicBoolWrap {
    pub fn new(value: bool) -> Self {
        Self(Arc::new(AtomicBool::new(value)))
    }
    pub fn get(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
    pub fn set(&self, value: bool) {
        self.0.store(value, Ordering::Relaxed);
    }
}

impl PlayerHandle {
    pub fn send_message(&self, mut message: Value) {
        if message.get("nonce").is_none() {
            message["nonce"] = Value::String(uuid::Uuid::new_v4().to_string());
        }
        let _ = self.tx.send(OutMsg::Json(message));
    }

    pub fn send_ack(&self, nonce: Option<&str>) {
        let nonce = nonce
            .map(|value| value.to_string())
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let _ = self.tx.send(OutMsg::Json(json!({
            "status": "ok",
            "code": "OK",
            "nonce": nonce,
        })));
    }

    pub fn send_error(&self, code: &str, nonce: Option<&str>) {
        let nonce = nonce
            .map(|value| value.to_string())
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let _ = self.tx.send(OutMsg::Json(json!({
            "status": "failed",
            "code": code,
            "nonce": nonce,
        })));
    }

    pub fn disconnect(&self) {
        let _ = self.tx.send(OutMsg::Close);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum RoomState {
    Waiting,
    Banning,
    Ingame,
    Finished,
}

#[allow(dead_code)]
struct ScoreSnapshot {
    score: i64,
    total_note: i64,
    near: i64,
    received: i64,
    lost: i64,
    has_miss: bool,
}

struct RoomInner {
    state: RoomState,
    roster: (Vec<String>, Vec<i64>),
    banned: [bool; 2],
    ready: [bool; 2],
    disconnected: [bool; 2],
    finished: [bool; 2],
    result_ids: [Option<String>; 2],
    judge: [[i64; 4]; 2],
    banned_indexes: [i64; 2],
    selected_chart: Option<String>,
    started_at: i64,
    results: [Option<PlayResult>; 2],
    last_scores: [Option<ScoreSnapshot>; 2],
    finished_at: [i64; 2],
    destroyed: bool,
}

const CLOCK_TOLERANCE_MS: i64 = 60_000;
const PLAYER_SILENCE_TIMEOUT_MS: i64 = 90_000;
const OPPONENT_FINISH_GRACE_MS: i64 = 5 * 60_000;
const ROUND_TIMEOUT_MS: i64 = 10 * 60_000;

pub struct Room {
    pub id: String,
    app: Weak<App>,
    manager: Weak<RoomsManager>,
    pub players: Vec<PlayerHandle>,
    inner: Mutex<RoomInner>,
}

fn now_ms() -> i64 {
    util::now_millis()
}

impl Room {
    fn new(
        app: Weak<App>,
        manager: Weak<RoomsManager>,
        players: [PlayerHandle; 2],
    ) -> Arc<Self> {
        let roster = build_roster(app.upgrade().as_deref());
        let room = Arc::new(Self {
            id: uuid::Uuid::new_v4().to_string(),
            app,
            manager,
            players: players.to_vec(),
            inner: Mutex::new(RoomInner {
                state: RoomState::Waiting,
                roster,
                banned: [false, false],
                ready: [false, false],
                disconnected: [false, false],
                finished: [false, false],
                result_ids: [None, None],
                judge: [[0; 4]; 2],
                banned_indexes: [-1, -1],
                selected_chart: None,
                started_at: 0,
                results: [None, None],
                last_scores: [None, None],
                finished_at: [0, 0],
                destroyed: false,
            }),
        });
        tracing::info!(
            "Room {} created for {} and {}",
            room.id,
            room.players[0].username,
            room.players[1].username
        );
        room
    }

    pub fn start(self: &Arc<Self>) {
        let room = Arc::clone(self);
        tokio::spawn(async move {
            room.begin().await;
        });
    }

    fn index_of(&self, player_id: &str) -> Option<usize> {
        self.players.iter().position(|player| player.id == player_id)
    }

    fn is_destroyed(&self) -> bool {
        self.inner.lock().unwrap().destroyed
    }

    pub fn on_player_set_ban(&self, player_id: &str, chart_index: i64) -> bool {
        let Some(index) = self.index_of(player_id) else {
            return false;
        };
        let mut inner = self.inner.lock().unwrap();
        if inner.destroyed || inner.state != RoomState::Banning {
            return false;
        }
        if chart_index < -1 || chart_index >= inner.roster.0.len() as i64 {
            return false;
        }
        if inner.banned[index] {
            return inner.banned_indexes[index] == chart_index;
        }
        inner.banned[index] = true;
        inner.banned_indexes[index] = chart_index;
        true
    }

    pub fn on_player_ready(&self, player_id: &str) -> bool {
        let Some(index) = self.index_of(player_id) else {
            return false;
        };
        let mut inner = self.inner.lock().unwrap();
        if inner.destroyed
            || inner.state != RoomState::Banning
            || inner.selected_chart.is_none()
        {
            return false;
        }
        inner.ready[index] = true;
        true
    }

    pub fn on_player_update_score(&self, player_id: &str, data: &Value) -> bool {
        let Some(index) = self.index_of(player_id) else {
            return false;
        };
        {
            let mut inner = self.inner.lock().unwrap();
            if inner.destroyed || inner.state != RoomState::Ingame || inner.finished[index] {
                return false;
            }
            inner.last_scores[index] = Some(ScoreSnapshot {
                score: util::as_i64(data.get("score").unwrap_or(&Value::Null)).unwrap_or(0),
                total_note: util::as_i64(data.get("totalNote").unwrap_or(&Value::Null))
                    .unwrap_or(0),
                near: util::as_i64(data.get("near").unwrap_or(&Value::Null)).unwrap_or(0),
                received: util::as_i64(data.get("received").unwrap_or(&Value::Null))
                    .unwrap_or(0),
                lost: util::as_i64(data.get("lost").unwrap_or(&Value::Null)).unwrap_or(0),
                has_miss: data
                    .get("hasMiss")
                    .and_then(|value| value.as_bool())
                    .unwrap_or(false),
            });
        }
        self.players[1 - index].send_message(json!({
            "status": "ok",
            "action": "opponentScoreUpdate",
            "data": data,
        }));
        true
    }

    pub async fn on_player_done_playing(&self, player_id: &str, message: &Value) -> bool {
        let Some(index) = self.index_of(player_id) else {
            return false;
        };
        let result_id = message
            .get("data")
            .and_then(|data| data.get("resultId"))
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string();
        if result_id.is_empty() {
            return false;
        }
        {
            let inner = self.inner.lock().unwrap();
            if inner.destroyed
                || inner.disconnected[index]
                || !matches!(inner.state, RoomState::Ingame | RoomState::Finished)
            {
                return false;
            }
            if inner.finished[index] {
                return inner.result_ids[index].as_deref() == Some(result_id.as_str());
            }
        }

        let mut result: Option<PlayResult> = None;
        if let Some(app) = self.app.upgrade() {
            result = play::get_chart_play_by_only_id(&app, &result_id)
                .await
                .ok()
                .flatten();
        }

        let (owned, fresh, chart_matches, started_at, selected) = {
            let inner = self.inner.lock().unwrap();
            let owned = result
                .as_ref()
                .map(|result| result.user_id == player_id)
                .unwrap_or(false);
            let fresh = owned
                && result
                    .as_ref()
                    .map(|result| result.created_at.timestamp_millis() >= inner.started_at - CLOCK_TOLERANCE_MS)
                    .unwrap_or(false);
            let chart_matches = owned
                && result
                    .as_ref()
                    .map(|result| {
                        normalize_chart_id(&result.chart_id)
                            == normalize_chart_id(inner.selected_chart.as_deref().unwrap_or(""))
                    })
                    .unwrap_or(false);
            (owned, fresh, chart_matches, inner.started_at, inner.selected_chart.clone())
        };
        let _ = owned;

        let mut accepted = None;
        if fresh {
            accepted = result.clone();
            if !chart_matches {
                tracing::warn!(
                    room = %self.id,
                    player = %player_id,
                    result_chart = result.as_ref().map(|r| r.chart_id.clone()).unwrap_or_default(),
                    selected_chart = selected.unwrap_or_default(),
                    "chart id mismatch for player, using uploaded result anyway"
                );
            }
        } else if let Some(app) = self.app.upgrade() {
            if let Ok(latest) = play::get_latest_play_since(
                &app,
                player_id,
                chrono::DateTime::from_timestamp_millis(started_at - CLOCK_TOLERANCE_MS)
                    .unwrap_or_else(util::now),
            )
            .await
            {
                accepted = latest;
            }
            tracing::warn!(
                room = %self.id,
                player = %player_id,
                result_id = %result_id,
                "battle result not accepted, falling back to recent play result"
            );
        }

        let judge = judge_details(message);
        let mut inner = self.inner.lock().unwrap();
        if inner.destroyed {
            return false;
        }
        inner.results[index] = accepted;
        inner.result_ids[index] = Some(result_id);
        inner.judge[index] = judge;
        inner.finished[index] = true;
        inner.finished_at[index] = now_ms();
        true
    }

    pub fn on_player_disconnect(&self, player_id: &str) {
        let Some(index) = self.index_of(player_id) else {
            return;
        };
        let (notify, destroy) = {
            let mut inner = self.inner.lock().unwrap();
            if inner.destroyed || inner.disconnected[index] {
                return;
            }
            inner.disconnected[index] = true;
            let opposite = 1 - index;
            let notify = if inner.state != RoomState::Finished
                && !inner.disconnected[opposite]
                && matches!(inner.state, RoomState::Waiting | RoomState::Banning)
            {
                Some("cancelMatch")
            } else if inner.state == RoomState::Ingame && !inner.disconnected[opposite] {
                Some("opponentOffline")
            } else {
                None
            };
            let destroy = inner.state != RoomState::Ingame
                || inner.disconnected.iter().all(|flag| *flag);
            (notify, destroy)
        };
        if let Some(action) = notify {
            self.players[1 - index].send_message(json!({
                "status": "ok",
                "action": action,
                "data": { "reason": "OPPONENT_CANCEL" },
            }));
        }
        if destroy {
            self.destroy();
        }
    }

    pub fn destroy(&self) {
        let players = {
            let mut inner = self.inner.lock().unwrap();
            if inner.destroyed {
                return;
            }
            inner.destroyed = true;
            inner.state = RoomState::Finished;
            self.players.clone()
        };
        if let Some(manager) = self.manager.upgrade() {
            manager.forget_room(&self.id);
        }
        for player in players {
            player.disconnect();
        }
    }

    fn broadcast(&self, message: Value) {
        for player in &self.players {
            player.send_message(message.clone());
        }
    }

    fn send_match_success(&self) {
        let (tracks, diffs) = {
            let inner = self.inner.lock().unwrap();
            (inner.roster.0.clone(), inner.roster.1.clone())
        };
        let effects: Vec<Value> = vec![Value::Null; tracks.len()];
        for index in 0..2 {
            let other = 1 - index;
            let player = &self.players[index];
            let opponent = &self.players[other];
            player.send_message(json!({
                "status": "ok",
                "action": "matchSuccess",
                "data": {
                    "roomId": self.id,
                    "chartInfo": {
                        "trackList": tracks,
                        "diffList": diffs,
                        "chartSpeacialEffectList": effects,
                    },
                    "opponentId": opponent.id,
                    "opponentRating": if opponent.is_hidden_rating.get() { -1 } else { opponent.rating },
                    "opponentBattleRating": opponent.battle_rating,
                    "opponentStyle": {
                        "skin": opponent.style.skin,
                        "bg": opponent.style.bg,
                        "title": opponent.style.title,
                    },
                    "opponentUsername": if opponent.is_hidden_info.get() { "[Player]".to_string() } else { opponent.username.clone() },
                    "opponentUsernameMask": if opponent.is_hidden_info.get() { "[Player]".to_string() } else { opponent.username_mask.clone() },
                    "opponentLevel": opponent.level.load(Ordering::Relaxed),
                    "opponentIsPrdOnline": opponent.is_prd_online.get(),
                }
            }));
        }
    }

    async fn begin(self: Arc<Self>) {
        let tracks_len = {
            let inner = self.inner.lock().unwrap();
            inner.roster.0.len()
        };
        if tracks_len < 5 {
            self.broadcast(json!({
                "status": "ok",
                "action": "cancelMatch",
                "data": { "reason": "SONG_NOT_ENOUGH" },
            }));
            self.destroy();
            return;
        }

        if let Some(app) = self.app.upgrade() {
            for index in 0..2 {
                let filter = json!({
                    "userId": self.players[index].id,
                    "roomId": self.id,
                });
                let update = json!({
                    "$setOnInsert": { "opponentId": self.players[1 - index].id }
                });
                let _ = app
                    .store
                    .find_one_and_update::<BattleParticipation>(&filter, &update, true)
                    .await;
            }
        }
        if self.is_destroyed() {
            return;
        }
        self.broadcast(json!({ "status": "ok", "action": "matchConfirm", "data": {} }));
        self.send_match_success();
        self.ban_phase().await;
    }

    async fn ban_phase(self: &Arc<Self>) {
        {
            let mut inner = self.inner.lock().unwrap();
            if inner.destroyed || inner.state != RoomState::Waiting {
                return;
            }
            inner.state = RoomState::Banning;
        }

        loop {
            {
                let inner = self.inner.lock().unwrap();
                if inner.destroyed || inner.disconnected[0] || inner.disconnected[1] {
                    return;
                }
                if inner.banned[0] && inner.banned[1] {
                    break;
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }

        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        {
            let inner = self.inner.lock().unwrap();
            if inner.destroyed || inner.disconnected[0] || inner.disconnected[1] {
                return;
            }
        }

        let response = {
            let mut inner = self.inner.lock().unwrap();
            let candidates: Vec<usize> = (0..inner.roster.0.len())
                .filter(|index| !inner.banned_indexes.contains(&(*index as i64)))
                .collect();
            if candidates.is_empty() {
                return;
            }
            let chosen = {
                use rand::Rng;
                let mut rng = rand::thread_rng();
                candidates[rng.gen_range(0..candidates.len())]
            };
            let diff = inner.roster.1[chosen];
            let difficulty = ["detected", "invaded", "massive", "reboot"]
                .get(diff as usize)
                .copied()
                .unwrap_or("invaded");
            inner.selected_chart = Some(format!("{}/{}", inner.roster.0[chosen], difficulty));
            let banned = inner.banned_indexes;
            json!({
                "status": "ok",
                "action": "annoFinnalChart",
                "data": {
                    "banChartIndex": banned,
                    "trackId": inner.roster.0[chosen],
                    "chartDiff": diff,
                    "chartSpeacialEffect": Value::Null,
                }
            })
        };
        self.broadcast(response);

        loop {
            {
                let inner = self.inner.lock().unwrap();
                if inner.destroyed || inner.disconnected[0] || inner.disconnected[1] {
                    return;
                }
                if inner.ready[0] && inner.ready[1] {
                    break;
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        self.ingame_phase().await;
    }

    async fn ingame_phase(self: &Arc<Self>) {
        {
            let mut inner = self.inner.lock().unwrap();
            if inner.destroyed || inner.state != RoomState::Banning {
                return;
            }
            inner.state = RoomState::Ingame;
            inner.started_at = now_ms();
            inner.finished_at = [0, 0];
            for player in &self.players {
                player.last_seen.store(now_ms(), Ordering::Relaxed);
            }
        }
        self.broadcast(json!({ "status": "ok", "action": "allPlayerReady", "data": {} }));

        loop {
            let done = {
                let mut inner = self.inner.lock().unwrap();
                if inner.destroyed {
                    return;
                }
                let done = (0..2).all(|index| inner.finished[index] || inner.disconnected[index]);
                if done {
                    true
                } else {
                    let now = now_ms();
                    for index in 0..2 {
                        if inner.finished[index] || inner.disconnected[index] {
                            continue;
                        }
                        let opponent = 1 - index;
                        let silent = now - self.players[index].last_seen.load(Ordering::Relaxed)
                            > PLAYER_SILENCE_TIMEOUT_MS;
                        let opponent_finished_long_ago = inner.finished[opponent]
                            && now - inner.finished_at[opponent] > OPPONENT_FINISH_GRACE_MS;
                        let round_overdue = now - inner.started_at > ROUND_TIMEOUT_MS;
                        if !silent && !opponent_finished_long_ago && !round_overdue {
                            continue;
                        }
                        tracing::warn!(
                            room = %self.id,
                            player = %self.players[index].username,
                            silent,
                            opponent_finished_long_ago,
                            round_overdue,
                            "player did not finish"
                        );
                        inner.disconnected[index] = true;
                        if !inner.disconnected[opponent] && !inner.finished[opponent] {
                            self.players[opponent].send_message(json!({
                                "status": "ok",
                                "action": "opponentOffline",
                                "data": { "reason": "OPPONENT_CANCEL" },
                            }));
                        }
                    }
                    (0..2).all(|index| inner.finished[index] || inner.disconnected[index])
                }
            };
            if done {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }

        let (score1, score2, judge, disconnected, results, destroyed) = {
            let mut inner = self.inner.lock().unwrap();
            if inner.destroyed {
                return;
            }
            inner.state = RoomState::Finished;
            (
                build_player_score(&inner, 0),
                build_player_score(&inner, 1),
                inner.judge,
                inner.disconnected,
                [inner.results[0].clone(), inner.results[1].clone()],
                inner.destroyed,
            )
        };
        let _ = destroyed;

        let player1 = &self.players[0];
        let player2 = &self.players[1];

        let player1_win: Option<bool> = if disconnected[0] != disconnected[1] {
            Some(!disconnected[0])
        } else if let (Some(result1), Some(result2)) = (&results[0], &results[1]) {
            if result1.score == result2.score {
                None
            } else {
                Some(result1.score > result2.score)
            }
        } else {
            let left = score1.get("score").and_then(|v| v.as_i64()).unwrap_or(0);
            let right = score2.get("score").and_then(|v| v.as_i64()).unwrap_or(0);
            if left == right {
                None
            } else {
                Some(left > right)
            }
        };

        player1.send_message(json!({
            "status": "ok",
            "action": "gameOver",
            "data": {
                "isWin": player1_win,
                "beforeRating": player1.battle_rating,
                "ratingChanges": 0,
                "afterRating": player1.battle_rating,
                "opponentRating": player2.battle_rating,
                "opponentScore": score2,
                "opponentJudgeDetails": judge[1],
            }
        }));
        let player2_win = player1_win.map(|win| !win);
        player2.send_message(json!({
            "status": "ok",
            "action": "gameOver",
            "nonce": uuid::Uuid::new_v4().to_string(),
            "data": {
                "isWin": player2_win,
                "beforeRating": player2.battle_rating,
                "ratingChanges": 0,
                "afterRating": player2.battle_rating,
                "opponentRating": player1.battle_rating,
                "opponentScore": score1,
                "opponentJudgeDetails": judge[0],
            }
        }));

        let me = Arc::clone(self);
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            me.destroy();
        });
    }
}

fn build_player_score(inner: &RoomInner, index: usize) -> Value {
    let result = inner.results[index].as_ref();
    let last = inner.last_scores[index].as_ref();
    let score = result
        .map(|result| result.score)
        .or_else(|| last.map(|last| last.score))
        .unwrap_or(0);
    json!({
        "score": score,
        "decryptedPlus": result.map(|r| r.stats.decrypted_plus).unwrap_or(0),
        "decrypted": result.map(|r| r.stats.decrypted).unwrap_or(0),
        "received": result.map(|r| r.stats.received).or_else(|| last.map(|l| l.received)).unwrap_or(0),
        "lost": result.map(|r| r.stats.lost).or_else(|| last.map(|l| l.lost)).unwrap_or(0),
        "grade": grade_from_score(score),
    })
}

fn build_roster(app: Option<&App>) -> (Vec<String>, Vec<i64>) {
    let Some(app) = app else {
        return (vec![], vec![]);
    };
    use rand::seq::SliceRandom;
    let mut available: Vec<&crate::services::game_data::SongData> = app
        .data
        .songs
        .iter()
        .filter(|song| {
            song.charts.invaded.unwrap_or(0.0) > 0.0 || song.charts.massive.unwrap_or(0.0) > 0.0
        })
        .collect();
    available.shuffle(&mut rand::thread_rng());
    let selected: Vec<&crate::services::game_data::SongData> =
        available.into_iter().take(5).collect();

    let tracks: Vec<String> = selected.iter().map(|song| song.song_id.clone()).collect();
    let diffs: Vec<i64> = selected
        .iter()
        .map(|song| {
            let mut difficulties = Vec::new();
            if song.charts.invaded.unwrap_or(0.0) > 0.0 {
                difficulties.push(1);
            }
            if song.charts.massive.unwrap_or(0.0) > 0.0 {
                difficulties.push(2);
            }
            if difficulties.is_empty() {
                difficulties.push(1);
            }
            let index = rand::Rng::gen_range(&mut rand::thread_rng(), 0..difficulties.len());
            difficulties[index]
        })
        .collect();
    (tracks, diffs)
}

struct ManagerInner {
    queue: Vec<PlayerHandle>,
    rooms: HashMap<String, Arc<Room>>,
    player_room: HashMap<String, String>,
}

pub struct RoomsManager {
    app: Weak<App>,
    self_weak: OnceLock<Weak<RoomsManager>>,
    inner: Mutex<ManagerInner>,
}

impl RoomsManager {
    pub fn new(app: &Arc<App>) -> Arc<Self> {
        let manager = Arc::new(Self {
            app: Arc::downgrade(app),
            self_weak: OnceLock::new(),
            inner: Mutex::new(ManagerInner {
                queue: vec![],
                rooms: HashMap::new(),
                player_room: HashMap::new(),
            }),
        });
        let _ = manager.self_weak.set(Arc::downgrade(&manager));
        manager
    }

    pub fn add_player(&self, player: PlayerHandle) -> bool {
        let pair = {
            let mut inner = self.inner.lock().unwrap();
            if inner.player_room.contains_key(&player.id)
                || inner.queue.iter().any(|item| item.id == player.id)
            {
                return false;
            }
            tracing::info!("{} added to queue", player.username);
            inner.queue.push(player);
            if inner.queue.len() >= 2 {
                let first = inner.queue.remove(0);
                let second = inner.queue.remove(0);
                Some((first, second))
            } else {
                None
            }
        };
        if let Some((first, second)) = pair {
            self.create_room(first, second);
        }
        true
    }

    fn create_room(&self, first: PlayerHandle, second: PlayerHandle) {
        let manager = self.self_weak.get().cloned().unwrap_or_default();
        let room = Room::new(self.app.clone(), manager, [first.clone(), second.clone()]);
        {
            let mut inner = self.inner.lock().unwrap();
            inner.rooms.insert(room.id.clone(), room.clone());
            inner
                .player_room
                .insert(first.id.clone(), room.id.clone());
            inner
                .player_room
                .insert(second.id.clone(), room.id.clone());
        }
        room.start();
    }

    pub fn has_player(&self, player_id: &str) -> bool {
        let inner = self.inner.lock().unwrap();
        inner.player_room.contains_key(player_id)
            || inner.queue.iter().any(|player| player.id == player_id)
    }

    pub fn get_room_by_player_id(&self, player_id: &str) -> Option<Arc<Room>> {
        let inner = self.inner.lock().unwrap();
        inner
            .player_room
            .get(player_id)
            .and_then(|room_id| inner.rooms.get(room_id))
            .cloned()
    }

    pub fn remove_from_queue(&self, player_id: &str) {
        let mut inner = self.inner.lock().unwrap();
        if let Some(index) = inner.queue.iter().position(|player| player.id == player_id) {
            let player = inner.queue.remove(index);
            tracing::info!("{} removed from queue", player.username);
        }
    }

    pub fn remove_player(&self, player_id: &str) {
        self.remove_from_queue(player_id);
        if let Some(room) = self.get_room_by_player_id(player_id) {
            if room.players.iter().any(|player| player.id == player_id) {
                room.on_player_disconnect(player_id);
                let mut inner = self.inner.lock().unwrap();
                if inner.player_room.get(player_id).map(|id| id == &room.id).unwrap_or(false) {
                    inner.player_room.remove(player_id);
                }
            }
        }
    }

    pub fn forget_room(&self, room_id: &str) {
        let mut inner = self.inner.lock().unwrap();
        if let Some(room) = inner.rooms.remove(room_id) {
            for player in &room.players {
                if inner.player_room.get(&player.id).map(|id| id == room_id).unwrap_or(false) {
                    inner.player_room.remove(&player.id);
                }
            }
        }
    }

#[allow(dead_code)]
    pub fn close(&self) {
        let rooms: Vec<Arc<Room>> = {
            let inner = self.inner.lock().unwrap();
            inner.rooms.values().cloned().collect()
        };
        for room in rooms {
            room.destroy();
        }
        let queued: Vec<PlayerHandle> = {
            let mut inner = self.inner.lock().unwrap();
            let queued = std::mem::take(&mut inner.queue);
            inner.rooms.clear();
            inner.player_room.clear();
            queued
        };
        for player in queued {
            player.disconnect();
        }
    }
}