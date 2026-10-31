<?php
declare(strict_types=1);

/**
 * 管理后台数据层。
 */

require_once __DIR__ . '/bootstrap.php';
require_once __DIR__ . '/ranking.php';

function admin_stats(): array
{
    web_tables_init();
    $db = app_db();
    $stats = [
        'users_total' => 0,
        'users_ranked' => 0,
        'admins_total' => 0,
        'invites_total' => 0,
        'invites_unused' => 0,
        'max_rating' => 0,
        'avg_rating' => 0.0,
    ];

    try {
        $row = $db->query(
            'SELECT COUNT(*) AS total,
                    SUM(CASE WHEN rating > 0 THEN 1 ELSE 0 END) AS ranked,
                    MAX(rating) AS max_rating,
                    AVG(CASE WHEN rating > 0 THEN rating END) AS avg_rating
             FROM users'
        )->fetch() ?: [];
        $stats['users_total'] = (int)($row['total'] ?? 0);
        $stats['users_ranked'] = (int)($row['ranked'] ?? 0);
        $stats['max_rating'] = (int)($row['max_rating'] ?? 0);
        $stats['avg_rating'] = (float)($row['avg_rating'] ?? 0);

        $stats['admins_total'] = (int)$db->query('SELECT COUNT(*) FROM web_admins')->fetchColumn();
        $stats['invites_total'] = (int)$db->query('SELECT COUNT(*) FROM web_invites')->fetchColumn();
        $stats['invites_unused'] = (int)$db->query('SELECT COUNT(*) FROM web_invites WHERE used_by IS NULL')->fetchColumn();
    } catch (Throwable $error) {
    }

    return $stats;
}

/**
 * @return array{0: string, 1: array<int,mixed>}
 */
function admin_user_search_sql(string $search): array
{
    $search = trim($search);
    if ($search === '') {
        return ['1 = 1', []];
    }
    $like = '%' . escape_like($search) . '%';
    $code = ltrim($search, '#');
    return [
        '(username LIKE ? OR email LIKE ? OR id LIKE ? OR CAST(username_code AS CHAR) = ?)',
        [$like, $like, $like, $code],
    ];
}

function admin_user_count(string $search = ''): int
{
    [$where, $params] = admin_user_search_sql($search);
    $stmt = app_db()->prepare('SELECT COUNT(*) FROM users WHERE ' . $where);
    $stmt->execute($params);
    return (int)$stmt->fetchColumn();
}

function admin_user_list(string $search = '', int $limit = 20, int $offset = 0): array
{
    [$where, $params] = admin_user_search_sql($search);
    $stmt = app_db()->prepare(
        'SELECT id, email, username, username_code, rating, battle_rating, data, created_at, updated_at
         FROM users WHERE ' . $where . ' ORDER BY created_at DESC, id DESC LIMIT ? OFFSET ?'
    );
    $index = 1;
    foreach ($params as $param) {
        $stmt->bindValue($index++, $param);
    }
    $stmt->bindValue($index++, max(1, $limit), PDO::PARAM_INT);
    $stmt->bindValue($index, max(0, $offset), PDO::PARAM_INT);
    $stmt->execute();

    return ranking_attach_user_meta(array_map('user_from_row', $stmt->fetchAll()));
}

function admin_find_user(string $identifier): ?array
{
    $identifier = trim($identifier);
    if ($identifier === '') {
        return null;
    }
    if (preg_match('/^[a-f0-9]{24}$/i', $identifier)) {
        return user_find_by_id(strtolower($identifier));
    }
    $user = user_find_by_email($identifier);
    if ($user !== null) {
        return $user;
    }
    return user_find_by_username($identifier);
}

/**
 * @return array{0: bool, 1: string}
 */
function admin_delete_user(string $identifier): array
{
    $user = admin_find_user($identifier);
    if ($user === null) {
        return [false, '该用户不存在'];
    }

    $me = current_user();
    if ($me !== null && (string)$me['id'] === (string)$user['id']) {
        return [false, '不能删除当前登录的管理员账号'];
    }

    if (!user_delete((string)$user['id'])) {
        return [false, '删除失败，请稍后重试'];
    }
    return [true, '账号（' . user_display_name($user) . '）及其关联数据已删除'];
}

function admin_set_admin(string $userId, bool $grant): bool
{
    web_tables_init();
    if ($grant) {
        $stmt = app_db()->prepare(
            "INSERT INTO web_admins (user_id, role, created_at) VALUES (?, 'admin', ?)
             ON DUPLICATE KEY UPDATE role = 'admin'"
        );
        $stmt->execute([$userId, db_now()]);
        return true;
    }
    $stmt = app_db()->prepare('DELETE FROM web_admins WHERE user_id = ?');
    $stmt->execute([$userId]);
    return true;
}

function admin_ban_user(string $userId, int $days, string $reason): void
{
    web_tables_init();
    $until = $days > 0 ? date('Y-m-d H:i:s', time() + $days * 86400) : null;
    $stmt = app_db()->prepare(
        'INSERT INTO web_bans (user_id, `until`, reason, created_at) VALUES (?, ?, ?, ?)
         ON DUPLICATE KEY UPDATE `until` = VALUES(`until`), reason = VALUES(reason)'
    );
    $stmt->execute([$userId, $until, function_exists('mb_substr') ? mb_substr($reason, 0, 255, 'UTF-8') : substr($reason, 0, 255), db_now()]);
}

function admin_unban_user(string $userId): void
{
    web_tables_init();
    app_db()->prepare('DELETE FROM web_bans WHERE user_id = ?')->execute([$userId]);
}

function admin_system_counts(): array
{
    web_tables_init();
    $tables = [
        'users', 'user_saves', 'play_results', 'mails', 'verifies',
        'rank_plays', 'battle_participations', 'rating_history',
        'web_invites', 'web_notifications', 'web_profiles', 'web_bans', 'web_admins',
    ];
    $counts = [];
    foreach ($tables as $table) {
        try {
            $counts[$table] = (int)app_db()->query("SELECT COUNT(*) FROM `{$table}`")->fetchColumn();
        } catch (Throwable $error) {
            $counts[$table] = 0;
        }
    }
    return $counts;
}

function admin_recalculate_all(): int
{
    @set_time_limit(0);
    if (load_songs() === []) {
        return -1;
    }
    $stmt = app_db()->query('SELECT DISTINCT user_id FROM play_results');
    $count = 0;
    foreach ($stmt->fetchAll() as $row) {
        recalculate_user_rating((string)$row['user_id']);
        $count++;
    }
    return $count;
}
