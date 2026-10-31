<?php
declare(strict_types=1);

/**
 * MySQL 连接（PDO）。
 * 数据库由 Node 游戏服务器创建；这里只读 users / play_results / user_saves 等表，
 * 并创建网站自己的 web_* 表与 rating_history。
 */

function app_db(): PDO
{
    static $pdo = null;
    if ($pdo instanceof PDO) {
        return $pdo;
    }

    $config = app_config();
    $db = is_array($config['db'] ?? null) ? $config['db'] : [];
    $host = (string)($db['host'] ?? '127.0.0.1');
    $port = (int)($db['port'] ?? 3306);
    $name = (string)($db['database'] ?? 'paradigm');
    $charset = (string)($db['charset'] ?? 'utf8mb4');

    $dsn = "mysql:host={$host};port={$port};dbname={$name};charset={$charset}";
    $pdo = new PDO($dsn, (string)($db['user'] ?? ''), (string)($db['password'] ?? ''), [
        PDO::ATTR_ERRMODE            => PDO::ERRMODE_EXCEPTION,
        PDO::ATTR_DEFAULT_FETCH_MODE => PDO::FETCH_ASSOC,
        PDO::ATTR_EMULATE_PREPARES   => false,
    ]);

    // 让 NOW(3) 与 PHP 的 date() 使用同一时区。
    $offset = date('P');
    $pdo->prepare('SET time_zone = ?')->execute([$offset]);

    return $pdo;
}

function db_now(): string
{
    return date('Y-m-d H:i:s.v');
}

/**
 * 网站自建表。调用方按需初始化，每个请求最多执行一次。
 */
function web_tables_init(): void
{
    static $done = false;
    if ($done) {
        return;
    }

    $db = app_db();
    $required = [
        'web_invites',
        'web_profiles',
        'web_bans',
        'web_admins',
        'web_notifications',
        'web_notification_reads',
        'web_password_resets',
        'rating_history',
    ];

    try {
        $existing = $db->query('SHOW TABLES')->fetchAll(PDO::FETCH_COLUMN);
        if (array_diff($required, $existing) === []) {
            $done = true;
            return;
        }
    } catch (Throwable $ignored) {
        // Fall through and let CREATE TABLE IF NOT EXISTS handle it.
    }

    $statements = [
        "CREATE TABLE IF NOT EXISTS `web_invites` (
            `code` VARCHAR(32) NOT NULL,
            `note` VARCHAR(100) NOT NULL DEFAULT '',
            `created_at` DATETIME(3) NOT NULL,
            `created_by` CHAR(24) NULL,
            `used_by` CHAR(24) NULL,
            `used_at` DATETIME(3) NULL,
            PRIMARY KEY (`code`),
            KEY `idx_web_invites_used_by` (`used_by`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci",
        "CREATE TABLE IF NOT EXISTS `web_profiles` (
            `user_id` CHAR(24) NOT NULL,
            `qq` VARCHAR(20) NOT NULL DEFAULT '',
            `updated_at` DATETIME(3) NOT NULL,
            PRIMARY KEY (`user_id`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci",
        "CREATE TABLE IF NOT EXISTS `web_bans` (
            `user_id` CHAR(24) NOT NULL,
            `until` DATETIME(3) NULL,
            `reason` VARCHAR(255) NOT NULL DEFAULT '',
            `created_at` DATETIME(3) NOT NULL,
            PRIMARY KEY (`user_id`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci",
        "CREATE TABLE IF NOT EXISTS `web_admins` (
            `user_id` CHAR(24) NOT NULL,
            `role` VARCHAR(32) NOT NULL DEFAULT 'admin',
            `created_at` DATETIME(3) NOT NULL,
            PRIMARY KEY (`user_id`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci",
        "CREATE TABLE IF NOT EXISTS `web_notifications` (
            `id` BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
            `title` VARCHAR(120) NOT NULL,
            `body` TEXT NOT NULL,
            `created_by` CHAR(24) NULL,
            `created_at` DATETIME(3) NOT NULL,
            `is_active` TINYINT(1) NOT NULL DEFAULT 1,
            PRIMARY KEY (`id`),
            KEY `idx_web_notifications_created` (`created_at`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci",
        "CREATE TABLE IF NOT EXISTS `web_notification_reads` (
            `notification_id` BIGINT UNSIGNED NOT NULL,
            `user_id` CHAR(24) NOT NULL,
            `read_at` DATETIME(3) NOT NULL,
            PRIMARY KEY (`notification_id`, `user_id`),
            KEY `idx_web_notification_reads_user` (`user_id`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci",
        "CREATE TABLE IF NOT EXISTS `web_password_resets` (
            `id` BIGINT UNSIGNED NOT NULL AUTO_INCREMENT,
            `user_id` CHAR(24) NOT NULL,
            `token_hash` CHAR(64) NOT NULL,
            `created_at` DATETIME(3) NOT NULL,
            `expires_at` DATETIME(3) NOT NULL,
            `used_at` DATETIME(3) NULL,
            PRIMARY KEY (`id`),
            UNIQUE KEY `uq_web_password_resets_token` (`token_hash`),
            KEY `idx_web_password_resets_user` (`user_id`)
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

    foreach ($statements as $statement) {
        $db->exec($statement);
    }
    $done = true;
}
