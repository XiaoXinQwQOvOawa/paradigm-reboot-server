use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use sqlx::mysql::MySqlPool;

use crate::battle::linker::LinkerClient;
use crate::battle::manager::RoomsManager;
use crate::config::Config;
use crate::crypto::AesKey;
use crate::db::store::DocumentStore;
use crate::services::email::Mailer;
use crate::services::game_data::GameData;

#[derive(Clone, Debug)]
pub struct ActionCode {
    pub code: String,
    pub expires_at: i64,
}

pub struct App {
    pub config: Config,
    pub pool: MySqlPool,
    pub store: DocumentStore,
    pub data: GameData,
    pub mailer: Mailer,
    pub aes: AesKey,
    pub battle_aes: AesKey,
    pub action_codes: Mutex<HashMap<String, ActionCode>>,
    pub api_action_codes: Mutex<HashMap<String, ActionCode>>,
    pub http: reqwest::Client,
    pub rooms: OnceLock<Arc<RoomsManager>>,
    pub linker: OnceLock<Arc<LinkerClient>>,
}

impl App {
    pub async fn new(config: Config) -> Result<Arc<Self>, String> {
        let aes = AesKey::from_str(&config.aes_key)
            .map_err(|error| format!("AES_KEY invalid: {error}"))?;
        let battle_aes = AesKey::from_str(&config.battle_aes_key)
            .map_err(|error| format!("BATTLE_AES_KEY invalid: {error}"))?;

        let pool = crate::db::connect(&config).await?;
        let data = GameData::load(&config.data_dir, config.assets_dir.clone())?;
        let mailer = Mailer::new(
            config.resend_api_key.clone(),
            config.resend_from.clone(),
            config.mail_debug,
        );
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::limited(10))
            .build()
            .map_err(|error| format!("failed to build http client: {error}"))?;

        let app = Arc::new(Self {
            store: DocumentStore::new(pool.clone()),
            config,
            pool,
            data,
            mailer,
            aes,
            battle_aes,
            action_codes: Mutex::new(HashMap::new()),
            api_action_codes: Mutex::new(HashMap::new()),
            http,
            rooms: OnceLock::new(),
            linker: OnceLock::new(),
        });
        Ok(app)
    }
}