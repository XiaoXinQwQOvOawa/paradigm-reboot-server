import fp from "fastify-plugin";
import mysql, { Pool } from "mysql2/promise";
import type { FastifyInstance } from "fastify";

declare module "fastify" {
    interface FastifyInstance {
        mysql: Pool;
    }
}

const SCHEMA = [
    `CREATE TABLE IF NOT EXISTS \`users\` (
        \`id\` CHAR(24) NOT NULL,
        \`email\` VARCHAR(255) NOT NULL,
        \`username\` VARCHAR(255) NOT NULL DEFAULT '',
        \`username_code\` INT NOT NULL DEFAULT 0,
        \`rating\` INT NOT NULL DEFAULT 0,
        \`battle_rating\` INT NOT NULL DEFAULT 0,
        \`data\` JSON NOT NULL,
        \`created_at\` DATETIME(3) NOT NULL,
        \`updated_at\` DATETIME(3) NOT NULL,
        PRIMARY KEY (\`id\`),
        UNIQUE KEY \`uq_users_email\` (\`email\`),
        UNIQUE KEY \`uq_users_username_code\` (\`username\`, \`username_code\`),
        KEY \`idx_users_battle_rating\` (\`battle_rating\`)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci`,
    `CREATE TABLE IF NOT EXISTS \`user_saves\` (
        \`id\` CHAR(24) NOT NULL,
        \`user_id\` CHAR(24) NOT NULL,
        \`data\` JSON NOT NULL,
        \`created_at\` DATETIME(3) NOT NULL,
        \`updated_at\` DATETIME(3) NOT NULL,
        PRIMARY KEY (\`id\`),
        UNIQUE KEY \`uq_user_saves_user\` (\`user_id\`)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci`,
    `CREATE TABLE IF NOT EXISTS \`play_results\` (
        \`id\` CHAR(24) NOT NULL,
        \`user_id\` CHAR(24) NOT NULL,
        \`chart_id\` VARCHAR(255) NOT NULL,
        \`score\` INT NOT NULL DEFAULT 0,
        \`rating\` INT NOT NULL DEFAULT 0,
        \`data\` JSON NOT NULL,
        \`created_at\` DATETIME(3) NOT NULL,
        \`updated_at\` DATETIME(3) NOT NULL,
        PRIMARY KEY (\`id\`),
        KEY \`idx_play_user_chart\` (\`user_id\`, \`chart_id\`),
        KEY \`idx_play_user_score\` (\`user_id\`, \`score\`)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci`,
    `CREATE TABLE IF NOT EXISTS \`mails\` (
        \`id\` CHAR(24) NOT NULL,
        \`sender\` VARCHAR(255) NOT NULL,
        \`broadcast\` TINYINT(1) NOT NULL DEFAULT 0,
        \`expire_at\` DATETIME(3) NULL,
        \`data\` JSON NOT NULL,
        \`created_at\` DATETIME(3) NOT NULL,
        \`updated_at\` DATETIME(3) NOT NULL,
        PRIMARY KEY (\`id\`),
        KEY \`idx_mails_sender\` (\`sender\`),
        KEY \`idx_mails_expire\` (\`expire_at\`),
        KEY \`idx_mails_broadcast\` (\`broadcast\`)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci`,
    `CREATE TABLE IF NOT EXISTS \`verifies\` (
        \`id\` CHAR(24) NOT NULL,
        \`email\` VARCHAR(255) NOT NULL,
        \`code\` VARCHAR(64) NOT NULL,
        \`data\` JSON NOT NULL,
        \`created_at\` DATETIME(3) NOT NULL,
        \`updated_at\` DATETIME(3) NOT NULL,
        PRIMARY KEY (\`id\`),
        UNIQUE KEY \`uq_verifies_email\` (\`email\`),
        UNIQUE KEY \`uq_verifies_code\` (\`code\`)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci`,
    `CREATE TABLE IF NOT EXISTS \`rank_plays\` (
        \`id\` CHAR(24) NOT NULL,
        \`user_id\` CHAR(24) NOT NULL,
        \`rank_id\` VARCHAR(255) NOT NULL,
        \`score\` INT NOT NULL DEFAULT 0,
        \`data\` JSON NOT NULL,
        \`created_at\` DATETIME(3) NOT NULL,
        \`updated_at\` DATETIME(3) NOT NULL,
        PRIMARY KEY (\`id\`),
        KEY \`idx_rank_plays_user\` (\`user_id\`)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci`,
    `CREATE TABLE IF NOT EXISTS \`battle_participations\` (
        \`id\` CHAR(24) NOT NULL,
        \`user_id\` CHAR(24) NOT NULL,
        \`room_id\` VARCHAR(255) NOT NULL,
        \`opponent_id\` CHAR(24) NOT NULL DEFAULT '',
        \`reported_at\` DATETIME(3) NULL,
        \`data\` JSON NOT NULL,
        \`created_at\` DATETIME(3) NOT NULL,
        \`updated_at\` DATETIME(3) NOT NULL,
        PRIMARY KEY (\`id\`),
        UNIQUE KEY \`uq_battle_user_room\` (\`user_id\`, \`room_id\`)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci`,
    `CREATE TABLE IF NOT EXISTS \`rating_history\` (
        \`id\` CHAR(24) NOT NULL,
        \`user_id\` CHAR(24) NOT NULL,
        \`rating\` INT NOT NULL DEFAULT 0,
        \`created_at\` DATETIME(3) NOT NULL,
        PRIMARY KEY (\`id\`),
        KEY \`idx_rating_history_user\` (\`user_id\`, \`created_at\`)
    ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci`,
];

export default fp(async (fastify: FastifyInstance) => {
    const config = fastify.config;
    const database = config.MYSQL_DATABASE;
    if (!/^[A-Za-z0-9_]+$/.test(database)) {
        throw new Error(`Invalid MYSQL_DATABASE: ${database}`);
    }

    const admin = await mysql.createConnection({
        host: config.MYSQL_HOST,
        port: config.MYSQL_PORT,
        user: config.MYSQL_USER,
        password: config.MYSQL_PASSWORD,
        charset: "utf8mb4",
    });
    try {
        await admin.query(
            `CREATE DATABASE IF NOT EXISTS \`${database}\` CHARACTER SET utf8mb4 COLLATE utf8mb4_0900_ai_ci`
        );
    } catch (error: any) {
        // A restricted account may only have privileges on an existing
        // database; schema.sql can be applied by an administrator instead.
        if (error?.code !== "ER_DBACCESS_DENIED_ERROR" && error?.code !== "ER_ACCESS_DENIED_ERROR") {
            throw error;
        }
    }
    await admin.end();

    const pool = mysql.createPool({
        host: config.MYSQL_HOST,
        port: config.MYSQL_PORT,
        user: config.MYSQL_USER,
        password: config.MYSQL_PASSWORD,
        database,
        connectionLimit: config.MYSQL_CONNECTION_LIMIT || 10,
        charset: "utf8mb4",
        jsonStrings: true,
        waitForConnections: true,
    });

    for (const statement of SCHEMA) {
        await pool.query(statement);
    }

    fastify.decorate("mysql", pool);
    fastify.addHook("onClose", async () => {
        await pool.end();
    });
});
