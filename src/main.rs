mod app;
mod battle;
mod config;
mod crypto;
mod db;
mod error;
mod http;
mod models;
mod services;
mod util;

use std::sync::Arc;

use axum::Router;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

use crate::app::App;
use crate::battle::linker::{LinkerClient};
use crate::battle::manager::RoomsManager;
use crate::config::Config;

async fn serve(app: Arc<App>, host: &str, port: u16, router: Router<Arc<App>>, name: &str) {
    let address = format!("{host}:{port}");
    let listener = match TcpListener::bind(&address).await {
        Ok(listener) => listener,
        Err(error) => {
            tracing::error!("{name} failed to bind {address}: {error}");
            return;
        }
    };
    tracing::info!("{name} listening on {address}");
    let router = router.with_state(app);
    if let Err(error) = axum::serve(listener, router).await {
        tracing::error!("{name} server error: {error}");
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn")),
        )
        .init();

    let dotenv_path = ".env";
    util::load_dotenv(dotenv_path);
    tracing::info!(
        dotenv = dotenv_path,
        mail_debug_raw = ?std::env::var("MAIL_DEBUG"),
        game_registration_raw = ?std::env::var("GAME_REGISTRATION_ENABLED"),
        "environment loaded"
    );

    let config = Config::from_env();
    tracing::info!(
        game_registration_enabled = config.game_registration_enabled,
        mail_debug = config.mail_debug,
        paradigm_online_enabled = config.paradigm_online_enabled,
        mysql_user = %config.mysql_user,
        "configuration loaded"
    );
    if let Err(error) = config.validate() {
        tracing::error!("invalid configuration: {error}");
        std::process::exit(1);
    }

    let app = match App::new(config).await {
        Ok(app) => app,
        Err(error) => {
            tracing::error!("failed to start: {error}");
            std::process::exit(1);
        }
    };

    let rooms = RoomsManager::new(&app);
    let _ = app.rooms.set(rooms);
    let linker = LinkerClient::new(&app);
    let _ = app.linker.set(linker.clone());
    linker.spawn();

    let host = app.config.host.clone();
    let game_port = app.config.port;
    let api_port = app.config.api_port;
    let battle_port = app.config.battle_port;

    let game_router = http::gameapi::router().route("/", axum::routing::get(http::root_page::root_page));
    let api_router = http::api::router();
    let battle_router = http::battle::router().route("/", axum::routing::get(http::root_page::root_page));

    let recalc_app = Arc::clone(&app);
    tokio::spawn(async move {
        if let Err(error) = services::play::recalculate_all_ratings(&recalc_app).await {
            tracing::error!("rating recalculation failed: {error}");
        }
    });

    tokio::join!(
        serve(Arc::clone(&app), &host, game_port, game_router, "game API"),
        serve(Arc::clone(&app), &host, api_port, api_router, "admin API"),
        serve(Arc::clone(&app), &host, battle_port, battle_router, "battle server"),
    );
}