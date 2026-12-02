use std::env;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Config {
    pub host: String,
    pub port: u16,
    pub api_port: u16,
    pub battle_port: u16,

    pub aes_key: String,
    pub battle_aes_key: String,
    pub jwt_secret: String,
    pub api_key: String,

    pub mysql_host: String,
    pub mysql_port: u16,
    pub mysql_user: String,
    pub mysql_password: String,
    pub mysql_database: String,
    pub mysql_connection_limit: u32,

    pub resend_api_key: String,
    pub resend_from: String,
    pub mail_debug: bool,

    pub public_api_base: String,
    pub hotassets_origin: String,

    pub cross_decode_use_linker: bool,
    pub cross_decode_linker_url: String,
    pub cross_decode_linker_token: String,

    pub config_default_ac: i64,
    pub config_default_dp: i64,
    pub config_default_navi: i64,

    pub paradigm_online_enabled: bool,
    pub paradigm_online_force_active: bool,

    pub game_registration_enabled: bool,

    pub data_dir: PathBuf,
    pub assets_dir: PathBuf,
}

fn text(name: &str, default: &str) -> String {
    env::var(name).unwrap_or_else(|_| default.to_string())
}

fn number<T: std::str::FromStr>(name: &str, default: T) -> T {
    env::var(name)
        .ok()
        .and_then(|value| value.trim().parse::<T>().ok())
        .unwrap_or(default)
}

fn flag(name: &str, default: bool) -> bool {
    match env::var(name) {
        Ok(value) => {
            let normalized = value.trim().to_ascii_lowercase();
            matches!(normalized.as_str(), "1" | "true" | "yes" | "on")
        }
        Err(_) => default,
    }
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            host: text("HOST", "127.0.0.1"),
            port: number("PORT", 3000),
            api_port: number("API_PORT", 3001),
            battle_port: number("BATTLE_PORT", 3002),

            aes_key: text("AES_KEY", ""),
            battle_aes_key: text("BATTLE_AES_KEY", ""),
            jwt_secret: text("JWT_SECRET", ""),
            api_key: text("API_KEY", ""),

            mysql_host: text("MYSQL_HOST", "127.0.0.1"),
            mysql_port: number("MYSQL_PORT", 3306),
            mysql_user: text("MYSQL_USER", "root"),
            mysql_password: text("MYSQL_PASSWORD", ""),
            mysql_database: text("MYSQL_DATABASE", "paradigm"),
            mysql_connection_limit: number("MYSQL_CONNECTION_LIMIT", 10),

            resend_api_key: text("RESEND_API_KEY", ""),
            resend_from: text("RESEND_FROM", ""),
            mail_debug: flag("MAIL_DEBUG", false),

            public_api_base: text("PUBLIC_API_BASE", ""),
            hotassets_origin: text("HOTASSETS_ORIGIN", ""),

            cross_decode_use_linker: flag("CROSS_DECODE_USE_LINKER", false),
            cross_decode_linker_url: text("CROSS_DECODE_LINKER_URL", ""),
            cross_decode_linker_token: text("CROSS_DECODE_LINKER_TOKEN", ""),

            config_default_ac: number("CONFIG_DEFAULT_AC", 0),
            config_default_dp: number("CONFIG_DEFAULT_DP", 0),
            config_default_navi: number("CONFIG_DEFAULT_NAVI", 0),

            paradigm_online_enabled: flag("PARADIGM_ONLINE_ENABLED", true),
            paradigm_online_force_active: flag("PARADIGM_ONLINE_FORCE_ACTIVE", false),

            game_registration_enabled: flag("GAME_REGISTRATION_ENABLED", false),

            data_dir: PathBuf::from(text("DATA_DIR", "data")),
            assets_dir: PathBuf::from(text("ASSETS_DIR", "assets")),
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.jwt_secret.is_empty() {
            return Err("JWT_SECRET must be set".into());
        }
        if !self
            .mysql_database
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            return Err(format!("Invalid MYSQL_DATABASE: {}", self.mysql_database));
        }
        if self.cross_decode_use_linker
            && (self.cross_decode_linker_url.is_empty()
                || self.cross_decode_linker_token.is_empty())
        {
            return Err(
                "CROSS_DECODE_LINKER_URL and CROSS_DECODE_LINKER_TOKEN must be set when CROSS_DECODE_USE_LINKER is true"
                    .into(),
            );
        }
        Ok(())
    }
}