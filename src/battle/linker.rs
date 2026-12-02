use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};

use futures_util::{SinkExt, StreamExt};
use serde::Serialize;
use serde_json::{json, Value};
use tokio::sync::Mutex as AsyncMutex;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

use crate::app::App;
use crate::battle::manager::PlayerHandle;
use crate::models::BattleParticipation;
use crate::services::play;
use crate::util;

type LinkerSocket = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;
type LinkerSink = futures_util::stream::SplitSink<LinkerSocket, Message>;
type SharedSink = Arc<AsyncMutex<LinkerSink>>;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PlayerStyle {
    pub skin: String,
    pub bg: String,
    pub title: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PlayerInfo {
    pub id: String,
    pub connection_id: String,
    pub username: String,
    pub username_mask: String,
    pub level: i64,
    pub rating: i64,
    pub battle_rating: i64,
    pub is_prd_online: bool,
    pub style: PlayerStyle,
}

#[derive(Clone, Debug, Default)]
struct RoundInfo {
    room_id: String,
    chart_id: Option<String>,
    started_at: Option<i64>,
}

struct LinkerInner {
    sink: Option<SharedSink>,
    users: HashMap<String, (PlayerHandle, PlayerInfo)>,
    rounds: HashMap<String, RoundInfo>,
    pending_scores: HashMap<String, Value>,
}

pub struct LinkerClient {
    app: Weak<App>,
    inner: Mutex<LinkerInner>,
    stopped: AtomicBool,
    generation: std::sync::atomic::AtomicU64,
}

impl LinkerClient {
    pub fn new(app: &Arc<App>) -> Arc<Self> {
        Arc::new(Self {
            app: Arc::downgrade(app),
            inner: Mutex::new(LinkerInner {
                sink: None,
                users: HashMap::new(),
                rounds: HashMap::new(),
                pending_scores: HashMap::new(),
            }),
            stopped: AtomicBool::new(false),
            generation: std::sync::atomic::AtomicU64::new(0),
        })
    }

    pub fn spawn(self: &Arc<Self>) {
        if let Some(app) = self.app.upgrade() {
            if !app.config.cross_decode_use_linker {
                return;
            }
            if app.config.cross_decode_linker_url.is_empty()
                || app.config.cross_decode_linker_token.is_empty()
            {
                tracing::error!("linker url/token not configured");
                return;
            }
        }
        let client = Arc::clone(self);
        tokio::spawn(async move {
            while !client.stopped.load(Ordering::Relaxed) {
                match client.connect_once().await {
                    Ok(()) => {}
                    Err(error) => {
                        tracing::warn!("linker connection failed: {error}");
                    }
                }
                client.clear_socket();
                if client.stopped.load(Ordering::Relaxed) {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
            }
        });
    }

    async fn connect_once(self: &Arc<Self>) -> Result<(), String> {
        let Some(app) = self.app.upgrade() else {
            return Err("app gone".into());
        };
        let url = app.config.cross_decode_linker_url.clone();
        let token = app.config.cross_decode_linker_token.clone();
        tracing::info!("Connecting to linker at {url}...");

        let mut builder = http::Request::builder().uri(&url);
        if !token.is_empty() {
            builder = builder.header("auth-token", token);
        }
        let request = builder
            .body(())
            .map_err(|error| format!("invalid linker request: {error}"))?;

        let (socket, _) = connect_async(request)
            .await
            .map_err(|error| format!("linker websocket error: {error}"))?;
        tracing::info!("Connected to linker");

        let (sink, mut stream) = socket.split();
        let sink: SharedSink = Arc::new(AsyncMutex::new(sink));
        let generation = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        {
            let mut inner = self.inner.lock().unwrap();
            inner.sink = Some(Arc::clone(&sink));
        }

        self.start_heartbeat(Arc::clone(&sink), generation);
        self.start_score_flusher(generation);

        while !self.stopped.load(Ordering::Relaxed) {
            let message = match stream.next().await {
                Some(Ok(message)) => message,
                Some(Err(error)) => {
                    tracing::warn!("linker stream error: {error}");
                    break;
                }
                None => break,
            };
            if let Message::Text(text) = message {
                if let Ok(value) = serde_json::from_str::<Value>(&text) {
                    self.handle_linker_message(&value).await;
                }
            }
        }
        Ok(())
    }

    fn start_heartbeat(self: &Arc<Self>, sink: SharedSink, generation: u64) {
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                {
                    let mut guard = sink.lock().await;
                    if guard.send(Message::Ping(Vec::new().into())).await.is_err() {
                        break;
                    }
                }
            }
            let _ = generation;
        });
    }

    fn start_score_flusher(self: &Arc<Self>, generation: u64) {
        let client = Arc::clone(self);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                if client.stopped.load(Ordering::Relaxed) {
                    break;
                }
                if client.generation.load(Ordering::Relaxed) != generation {
                    break;
                }
                client.flush_scores().await;
            }
        });
    }

    fn clear_socket(&self) {
        let (users, pending) = {
            let mut inner = self.inner.lock().unwrap();
            inner.sink = None;
            inner.rounds.clear();
            (
                std::mem::take(&mut inner.users),
                std::mem::take(&mut inner.pending_scores),
            )
        };
        let _ = pending;
        tracing::info!("Linker disconnected, closing all user connections");
        for (_, (player, _)) in users {
            player.disconnect();
        }
    }

    pub fn is_connected(&self) -> bool {
        self.inner.lock().unwrap().sink.is_some()
    }

#[allow(dead_code)]
    pub fn close(&self) {
        self.stopped.store(true, Ordering::Relaxed);
        self.clear_socket();
    }

    pub async fn handle_linker_message(self: &Arc<Self>, value: &Value) {
        let Some(target_id) = value.get("targetPlayerId").and_then(|v| v.as_str()) else {
            return;
        };
        let target_connection = value
            .get("targetConnectionId")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        let Some(message) = value.get("message").cloned() else {
            return;
        };

        let target = {
            let inner = self.inner.lock().unwrap();
            inner
                .users
                .get(target_id)
                .filter(|(_, info)| info.connection_id == target_connection)
                .map(|(player, _)| player.clone())
        };
        let Some(player) = target else {
            tracing::info!("Target player {target_id} not connected");
            return;
        };

        if message.get("action").and_then(|v| v.as_str()) == Some("matchSuccess") {
            if let Some(app) = self.app.upgrade() {
                let room_id = message
                    .get("data")
                    .and_then(|data| data.get("roomId"))
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                let opponent_id = message
                    .get("data")
                    .and_then(|data| data.get("opponentId"))
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                let _ = app
                    .store
                    .find_one_and_update::<BattleParticipation>(
                        &json!({ "userId": target_id, "roomId": room_id }),
                        &json!({ "$setOnInsert": { "opponentId": opponent_id } }),
                        true,
                    )
                    .await;
            }
        }

        let still_connected = {
            let inner = self.inner.lock().unwrap();
            inner.users.contains_key(target_id)
        };
        if !still_connected {
            return;
        }

        {
            let mut inner = self.inner.lock().unwrap();
            match message.get("action").and_then(|v| v.as_str()) {
                Some("matchSuccess") => {
                    let room_id = message
                        .get("data")
                        .and_then(|data| data.get("roomId"))
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string();
                    inner.rounds.insert(
                        target_id.to_string(),
                        RoundInfo {
                            room_id,
                            chart_id: None,
                            started_at: None,
                        },
                    );
                }
                Some("annoFinnalChart") => {
                    if let Some(round) = inner.rounds.get_mut(target_id) {
                        let track_id = message
                            .get("data")
                            .and_then(|data| data.get("trackId"))
                            .and_then(|v| v.as_str())
                            .unwrap_or_default();
                        let chart_diff = message
                            .get("data")
                            .and_then(|data| data.get("chartDiff"))
                            .and_then(|v| v.as_i64())
                            .unwrap_or(1);
                        let difficulty = ["detected", "invaded", "massive", "reboot"]
                            .get(chart_diff as usize)
                            .copied()
                            .unwrap_or("invaded");
                        round.chart_id = Some(format!("{track_id}/{difficulty}"));
                    }
                }
                Some("allPlayerReady") => {
                    if let Some(round) = inner.rounds.get_mut(target_id) {
                        if round.started_at.is_none() {
                            round.started_at = Some(util::now_millis());
                        }
                    }
                }
                _ => {}
            }
        }

        let mut message = message;
        if message.get("nonce").is_none() {
            message["nonce"] = Value::String(uuid::Uuid::new_v4().to_string());
        }
        player.send_message(message);
    }

    pub fn add_user(&self, player: PlayerHandle, info: PlayerInfo) -> bool {
        let mut inner = self.inner.lock().unwrap();
        if let Some((existing, _)) = inner.users.get(&info.id) {
            if existing.id != player.id {
                return false;
            }
        }
        inner.users.insert(info.id.clone(), (player, info));
        true
    }

    pub fn remove_user(self: &Arc<Self>, player_id: &str, notify: bool) {
        let removed = {
            let mut inner = self.inner.lock().unwrap();
            inner.rounds.remove(player_id);
            inner.pending_scores.remove(player_id);
            inner.users.remove(player_id)
        };
        if notify && self.is_connected() {
            if let Some((_, info)) = removed.clone() {
                let client = Arc::clone(self);
                let info = info.clone();
                tokio::spawn(async move {
                    client
                        .forward_plain(
                            &info,
                            json!({
                                "action": "cancelGame",
                                "timestamp": util::now_secs(),
                                "data": {},
                            }),
                        )
                        .await;
                });
            }
        }
    }

    pub async fn forward_to_linker(&self, info: &PlayerInfo, message: &Value) {
        if message.get("action").and_then(|v| v.as_str()) == Some("updateScore") {
            let mut inner = self.inner.lock().unwrap();
            inner.pending_scores.insert(info.id.clone(), message.clone());
            return;
        }

        let mut forward = json!({
            "message": message,
            "linker": true,
            "playerInfo": info,
        });

        if message.get("action").and_then(|v| v.as_str()) == Some("donePlaying") {
            let result_id = message
                .get("data")
                .and_then(|data| data.get("resultId"))
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let round = {
                let inner = self.inner.lock().unwrap();
                inner.rounds.get(&info.id).cloned()
            };
            let Some(round) = round else {
                return;
            };
            let Some(started_at) = round.started_at else {
                return;
            };
            let Some(app) = self.app.upgrade() else {
                return;
            };
            let result = play::get_chart_play_by_only_id(&app, result_id)
                .await
                .ok()
                .flatten();
            let Some(result) = result else {
                return;
            };
            let matches = result.user_id == info.id
                && round.chart_id.as_deref() == Some(result.chart_id.as_str())
                && result.created_at.timestamp_millis() >= started_at;
            if !matches {
                return;
            }
            let started = chrono::DateTime::from_timestamp_millis(started_at).unwrap_or_else(util::now);
            forward["playResult"] = json!({
                "roomId": round.room_id,
                "roundStartedAt": util::iso(started),
                "chartId": result.chart_id,
                "createdAt": util::iso(result.created_at),
                "score": result.score,
                "grade": result.grade,
                "combo": result.combo,
                "maxCombo": result.max_combo,
                "stats": {
                    "decrypted_plus": result.stats.decrypted_plus,
                    "decrypted": result.stats.decrypted,
                    "received": result.stats.received,
                    "lost": result.stats.lost,
                }
            });
            self.flush_scores().await;
        }

        self.send_to_linker(forward).await;
    }

    async fn forward_plain(&self, info: &PlayerInfo, message: Value) {
        self.send_to_linker(json!({
            "message": message,
            "linker": true,
            "playerInfo": info,
        }))
        .await;
    }

    async fn flush_scores(&self) {
        let pending: Vec<(String, Value, PlayerInfo)> = {
            let mut inner = self.inner.lock().unwrap();
            if inner.sink.is_none() {
                return;
            }
            let keys: Vec<String> = inner.pending_scores.keys().cloned().collect();
            let mut out = Vec::new();
            for key in keys {
                if let Some(message) = inner.pending_scores.remove(&key) {
                    if let Some((_, info)) = inner.users.get(&key) {
                        out.push((key, message, info.clone()));
                    }
                }
            }
            out
        };
        for (_, message, info) in pending {
            self.send_to_linker(json!({
                "linker": true,
                "playerInfo": info,
                "message": message,
            }))
            .await;
        }
    }

    async fn send_to_linker(&self, value: Value) {
        let sink = {
            let inner = self.inner.lock().unwrap();
            inner.sink.clone()
        };
        let Some(sink) = sink else {
            return;
        };
        let text = value.to_string();
        let mut guard = sink.lock().await;
        if let Err(error) = guard.send(Message::Text(text.into())).await {
            tracing::warn!("failed to send to linker: {error}");
        }
    }
}