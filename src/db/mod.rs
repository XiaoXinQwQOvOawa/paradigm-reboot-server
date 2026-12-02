pub mod store;

use sqlx::mysql::{MySqlConnectOptions, MySqlPool, MySqlPoolOptions};

use crate::config::Config;

pub const SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS `users` (
        `id` CHAR(24) NOT NULL,
        `email` VARCHAR(255) NOT NULL,
        `username` VARCHAR(255) NOT NULL DEFAULT '',
        `username_code` INT NOT NULL AUTO_INCREMENT,
        `rating` INT NOT NULL DEFAULT 0,
        `battle_rating` INT NOT NULL DEFAULT 0,
        `data` JSON NOT NULL,
        `created_at` DATETIME(3) NOT NULL,
        `updated_at` DATETIME(3) NOT NULL,
        PRIMARY KEY (`id`),
        UNIQUE KEY `uq_users_email` (`email`),
        UNIQUE KEY `uq_users_username_code` (`username_code`),
        KEY `idx_users_battle_rating` (`battle_rating`)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci",
    "CREATE TABLE IF NOT EXISTS `user_saves` (
        `id` CHAR(24) NOT NULL,
        `user_id` CHAR(24) NOT NULL,
        `data` JSON NOT NULL,
        `created_at` DATETIME(3) NOT NULL,
        `updated_at` DATETIME(3) NOT NULL,
        PRIMARY KEY (`id`),
        UNIQUE KEY `uq_user_saves_user` (`user_id`)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci",
    "CREATE TABLE IF NOT EXISTS `play_results` (
        `id` CHAR(24) NOT NULL,
        `user_id` CHAR(24) NOT NULL,
        `chart_id` VARCHAR(255) NOT NULL,
        `score` INT NOT NULL DEFAULT 0,
        `rating` INT NOT NULL DEFAULT 0,
        `data` JSON NOT NULL,
        `created_at` DATETIME(3) NOT NULL,
        `updated_at` DATETIME(3) NOT NULL,
        PRIMARY KEY (`id`),
        KEY `idx_play_user_chart` (`user_id`, `chart_id`),
        KEY `idx_play_user_score` (`user_id`, `score`)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci",
    "CREATE TABLE IF NOT EXISTS `mails` (
        `id` CHAR(24) NOT NULL,
        `sender` VARCHAR(255) NOT NULL,
        `broadcast` TINYINT(1) NOT NULL DEFAULT 0,
        `expire_at` DATETIME(3) NULL,
        `data` JSON NOT NULL,
        `created_at` DATETIME(3) NOT NULL,
        `updated_at` DATETIME(3) NOT NULL,
        PRIMARY KEY (`id`),
        KEY `idx_mails_sender` (`sender`),
        KEY `idx_mails_expire` (`expire_at`),
        KEY `idx_mails_broadcast` (`broadcast`)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci",
    "CREATE TABLE IF NOT EXISTS `verifies` (
        `id` CHAR(24) NOT NULL,
        `email` VARCHAR(255) NOT NULL,
        `code` VARCHAR(64) NOT NULL,
        `data` JSON NOT NULL,
        `created_at` DATETIME(3) NOT NULL,
        `updated_at` DATETIME(3) NOT NULL,
        PRIMARY KEY (`id`),
        UNIQUE KEY `uq_verifies_email` (`email`),
        UNIQUE KEY `uq_verifies_code` (`code`)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci",
    "CREATE TABLE IF NOT EXISTS `rank_plays` (
        `id` CHAR(24) NOT NULL,
        `user_id` CHAR(24) NOT NULL,
        `rank_id` VARCHAR(255) NOT NULL,
        `score` INT NOT NULL DEFAULT 0,
        `data` JSON NOT NULL,
        `created_at` DATETIME(3) NOT NULL,
        `updated_at` DATETIME(3) NOT NULL,
        PRIMARY KEY (`id`),
        KEY `idx_rank_plays_user` (`user_id`)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci",
    "CREATE TABLE IF NOT EXISTS `battle_participations` (
        `id` CHAR(24) NOT NULL,
        `user_id` CHAR(24) NOT NULL,
        `room_id` VARCHAR(255) NOT NULL,
        `opponent_id` CHAR(24) NOT NULL DEFAULT '',
        `reported_at` DATETIME(3) NULL,
        `data` JSON NOT NULL,
        `created_at` DATETIME(3) NOT NULL,
        `updated_at` DATETIME(3) NOT NULL,
        PRIMARY KEY (`id`),
        UNIQUE KEY `uq_battle_user_room` (`user_id`, `room_id`)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci",
    "CREATE TABLE IF NOT EXISTS `rating_history` (
        `id` CHAR(24) NOT NULL,
        `user_id` CHAR(24) NOT NULL,
        `rating` INT NOT NULL DEFAULT 0,
        `created_at` DATETIME(3) NOT NULL,
        PRIMARY KEY (`id`),
        KEY `idx_rating_history_user` (`user_id`, `created_at`)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci",
];

fn options(config: &Config, database: Option<&str>) -> MySqlConnectOptions {
    let mut options = MySqlConnectOptions::new()
        .host(&config.mysql_host)
        .port(config.mysql_port)
        .username(&config.mysql_user)
        .password(&config.mysql_password)
        .charset("utf8mb4");
    if let Some(database) = database {
        options = options.database(database);
    }
    options
}

fn is_access_denied(error: &sqlx::Error) -> bool {
    match error {
        sqlx::Error::Database(database) => matches!(
            database.code().as_deref(),
            Some("1044") | Some("1045") | Some("ER_DBACCESS_DENIED_ERROR")
                | Some("ER_ACCESS_DENIED_ERROR")
        ),
        _ => false,
    }
}

fn is_unknown_collation(error: &sqlx::Error) -> bool {
    match error {
        sqlx::Error::Database(database) => {
            database.code().as_deref() == Some("1273")
                || database.message().to_ascii_lowercase().contains("unknown collation")
        }
        _ => false,
    }
}

fn portable_collation(statement: &str) -> String {
    statement.replace("utf8mb4_0900_ai_ci", "utf8mb4_unicode_ci")
}

pub async fn connect(config: &Config) -> Result<MySqlPool, String> {
    let admin = MySqlPoolOptions::new()
        .max_connections(1)
        .connect_with(options(config, None))
        .await
        .map_err(|error| format!("failed to connect to MySQL: {error}"))?;

    let create = format!(
        "CREATE DATABASE IF NOT EXISTS `{}` CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_ai_ci",
        config.mysql_database
    );
    match sqlx::query(&create).execute(&admin).await {
        Ok(_) => {}
        Err(error) => {
            if is_unknown_collation(&error) {
                let fallback = portable_collation(&create);
                sqlx::query(&fallback)
                    .execute(&admin)
                    .await
                    .map_err(|error| format!("failed to create database: {error}"))?;
            } else if is_access_denied(&error) {
                tracing::warn!("MySQL account cannot create the database; assuming it exists");
            } else {
                return Err(format!("failed to create database: {error}"));
            }
        }
    }
    admin.close().await;

    let pool = MySqlPoolOptions::new()
        .max_connections(config.mysql_connection_limit.max(1))
        .connect_with(options(config, Some(&config.mysql_database)))
        .await
        .map_err(|error| format!("failed to connect to database: {error}"))?;

    for statement in SCHEMA {
        match sqlx::query(statement).execute(&pool).await {
            Ok(_) => {}
            Err(error) if is_unknown_collation(&error) => {
                let fallback = portable_collation(statement);
                sqlx::query(&fallback)
                    .execute(&pool)
                    .await
                    .map_err(|error| format!("failed to create schema: {error}"))?;
            }
            Err(error) => {
                return Err(format!("failed to create schema: {error}"));
            }
        }
    }

    Ok(pool)
}