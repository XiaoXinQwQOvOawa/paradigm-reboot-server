-- MySQL 8.0 schema for Paradih.
-- The server creates these tables automatically on startup, but this file is
-- handy for manual provisioning.

CREATE DATABASE IF NOT EXISTS `paradih`
  CHARACTER SET utf8mb4
  COLLATE utf8mb4_0900_ai_ci;

USE `paradih`;

CREATE TABLE IF NOT EXISTS `users` (
    `id` CHAR(24) NOT NULL,
    `email` VARCHAR(255) NOT NULL,
    `username` VARCHAR(255) NOT NULL DEFAULT '',
    `username_code` INT NOT NULL DEFAULT 0,
    `rating` INT NOT NULL DEFAULT 0,
    `battle_rating` INT NOT NULL DEFAULT 0,
    `data` JSON NOT NULL,
    `created_at` DATETIME(3) NOT NULL,
    `updated_at` DATETIME(3) NOT NULL,
    PRIMARY KEY (`id`),
    UNIQUE KEY `uq_users_email` (`email`),
    UNIQUE KEY `uq_users_username_code` (`username`, `username_code`),
    KEY `idx_users_battle_rating` (`battle_rating`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;

CREATE TABLE IF NOT EXISTS `user_saves` (
    `id` CHAR(24) NOT NULL,
    `user_id` CHAR(24) NOT NULL,
    `data` JSON NOT NULL,
    `created_at` DATETIME(3) NOT NULL,
    `updated_at` DATETIME(3) NOT NULL,
    PRIMARY KEY (`id`),
    UNIQUE KEY `uq_user_saves_user` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;

CREATE TABLE IF NOT EXISTS `play_results` (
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
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;

CREATE TABLE IF NOT EXISTS `mails` (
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
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;

CREATE TABLE IF NOT EXISTS `verifies` (
    `id` CHAR(24) NOT NULL,
    `email` VARCHAR(255) NOT NULL,
    `code` VARCHAR(64) NOT NULL,
    `data` JSON NOT NULL,
    `created_at` DATETIME(3) NOT NULL,
    `updated_at` DATETIME(3) NOT NULL,
    PRIMARY KEY (`id`),
    UNIQUE KEY `uq_verifies_email` (`email`),
    UNIQUE KEY `uq_verifies_code` (`code`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;

CREATE TABLE IF NOT EXISTS `rank_plays` (
    `id` CHAR(24) NOT NULL,
    `user_id` CHAR(24) NOT NULL,
    `rank_id` VARCHAR(255) NOT NULL,
    `score` INT NOT NULL DEFAULT 0,
    `data` JSON NOT NULL,
    `created_at` DATETIME(3) NOT NULL,
    `updated_at` DATETIME(3) NOT NULL,
    PRIMARY KEY (`id`),
    KEY `idx_rank_plays_user` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;

CREATE TABLE IF NOT EXISTS `battle_participations` (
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
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;

CREATE TABLE IF NOT EXISTS `rating_history` (
    `id` CHAR(24) NOT NULL,
    `user_id` CHAR(24) NOT NULL,
    `rating` INT NOT NULL DEFAULT 0,
    `created_at` DATETIME(3) NOT NULL,
    PRIMARY KEY (`id`),
    KEY `idx_rating_history_user` (`user_id`, `created_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;
