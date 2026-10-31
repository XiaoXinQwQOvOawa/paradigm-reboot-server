<?php
declare(strict_types=1);

/**
 * 排行榜、玩家统计与展示辅助。
 */

require_once __DIR__ . '/bootstrap.php';

function escape_like(string $value): string
{
    return str_replace(['\\', '%', '_'], ['\\\\', '\\%', '\\_'], $value);
}

function ranking_stats(): array
{
    $db = app_db();
    $row = $db->query(
        'SELECT COUNT(*) AS total,
                SUM(CASE WHEN rating > 0 THEN 1 ELSE 0 END) AS ranked,
                MAX(rating) AS max_rating,
                AVG(CASE WHEN rating > 0 THEN rating END) AS avg_rating
         FROM users'
    )->fetch() ?: [];

    $distribution = [];
    foreach (rating_frames() as $frame) {
        $distribution[$frame['key']] = 0;
    }
    $stmt = $db->query('SELECT rating FROM users WHERE rating > 0');
    foreach ($stmt->fetchAll() as $ratingRow) {
        $frame = rating_frame_of((int)$ratingRow['rating'] / rating_scale());
        $distribution[$frame['key']]++;
    }

    $frames = [];
    foreach (rating_frames() as $frame) {
        $frames[] = $frame + ['count' => $distribution[$frame['key']] ?? 0];
    }

    return [
        'players_total' => (int)($row['total'] ?? 0),
        'ranked_total'  => (int)($row['ranked'] ?? 0),
        'max_rating'    => (int)($row['max_rating'] ?? 0),
        'avg_rating'    => (float)($row['avg_rating'] ?? 0),
        'frames'        => $frames,
    ];
}

/**
 * @return array{0: string, 1: array<int,mixed>}
 */
function ranking_where(string $search, string $tier): array
{
    $where = ['rating > 0'];
    $params = [];

    $search = trim($search);
    if ($search !== '') {
        $where[] = 'username LIKE ?';
        $params[] = '%' . escape_like($search) . '%';
    }

    $frame = rating_frame_by_key($tier);
    if ($frame !== null) {
        $where[] = 'rating >= ?';
        $params[] = (int)round($frame['min'] * rating_scale());
        if ($frame['max'] !== null) {
            $where[] = 'rating < ?';
            $params[] = (int)round($frame['max'] * rating_scale());
        }
    }
    return [implode(' AND ', $where), $params];
}

function ranking_count(string $search = '', string $tier = 'all'): int
{
    [$where, $params] = ranking_where($search, $tier);
    $stmt = app_db()->prepare('SELECT COUNT(*) FROM users WHERE ' . $where);
    $stmt->execute($params);
    return (int)$stmt->fetchColumn();
}

function ranking_fetch(int $limit = 20, int $offset = 0, string $search = '', string $tier = 'all'): array
{
    [$where, $params] = ranking_where($search, $tier);
    $where = str_replace(['rating', 'username'], ['ranked.rating', 'ranked.username'], $where);

    $sql = 'WITH ranked AS (
                SELECT id, email, username, username_code, rating, created_at,
                       ROW_NUMBER() OVER (ORDER BY rating DESC, created_at ASC, id ASC) AS rank_no
                FROM users
                WHERE rating > 0
            )
            SELECT * FROM ranked WHERE ' . $where . ' ORDER BY rank_no ASC LIMIT ? OFFSET ?';

    $stmt = app_db()->prepare($sql);
    $index = 1;
    foreach ($params as $param) {
        $stmt->bindValue($index++, $param);
    }
    $stmt->bindValue($index++, max(1, $limit), PDO::PARAM_INT);
    $stmt->bindValue($index, max(0, $offset), PDO::PARAM_INT);
    $stmt->execute();

    $rows = [];
    foreach ($stmt->fetchAll() as $row) {
        $user = user_from_row($row);
        $user['rank_no'] = (int)$row['rank_no'];
        $rows[] = $user;
    }
    return ranking_attach_user_meta($rows);
}

function user_rank(array $user): ?int
{
    if ((int)$user['rating'] <= 0) {
        return null;
    }
    $stmt = app_db()->prepare(
        'SELECT COUNT(*) + 1 FROM users
         WHERE rating > 0
           AND (rating > ? OR (rating = ? AND (created_at < ? OR (created_at = ? AND id < ?))))'
    );
    $stmt->execute([
        (int)$user['rating'],
        (int)$user['rating'],
        (string)$user['created_at'],
        (string)$user['created_at'],
        (string)$user['id'],
    ]);
    $rank = (int)$stmt->fetchColumn();
    return $rank > 0 ? $rank : null;
}

function recent_users(int $limit = 6): array
{
    $stmt = app_db()->prepare(
        'SELECT id, email, username, username_code, rating, battle_rating, data, created_at, updated_at
         FROM users ORDER BY created_at DESC, id DESC LIMIT ?'
    );
    $stmt->bindValue(1, max(1, $limit), PDO::PARAM_INT);
    $stmt->execute();
    $users = array_map('user_from_row', $stmt->fetchAll());
    return ranking_attach_user_meta($users);
}

/** 给用户数组补上 qq / 封禁 / 管理员标记。 */
function ranking_attach_user_meta(array $users): array
{
    if ($users === []) {
        return [];
    }

    $ids = array_map(static fn(array $user): string => (string)$user['id'], $users);
    $qqMap = user_qq_map($ids);

    web_tables_init();
    $placeholders = implode(',', array_fill(0, count($ids), '?'));
    $stmt = app_db()->prepare("SELECT user_id, `until`, reason FROM web_bans WHERE user_id IN ({$placeholders})");
    $stmt->execute($ids);
    $banMap = [];
    foreach ($stmt->fetchAll() as $row) {
        $until = $row['until'] !== null && $row['until'] !== '' ? (string)$row['until'] : null;
        $untilTs = $until !== null ? db_time_to_ts($until) : false;
        $banMap[(string)$row['user_id']] = [
            'until' => $until,
            'reason' => (string)($row['reason'] ?? ''),
            'active' => $until === null || ($untilTs !== false && $untilTs > time()),
        ];
    }

    foreach ($users as &$user) {
        $id = (string)$user['id'];
        $user['qq'] = $qqMap[$id] ?? '';
        $ban = $banMap[$id] ?? null;
        $user['is_banned'] = (bool)($ban['active'] ?? false);
        $user['ban_reason'] = (string)($ban['reason'] ?? '');
        $user['ban_until'] = $ban['until'] ?? null;
        $user['is_admin'] = user_is_admin($user);
    }
    unset($user);
    return $users;
}

/* ============================ 单曲榜 ============================ */

function top_plays_count(string $search = ''): int
{
    $params = [];
    $where = 'p.rating > 0';
    if (trim($search) !== '') {
        $where .= ' AND u.username LIKE ?';
        $params[] = '%' . escape_like(trim($search)) . '%';
    }
    $stmt = app_db()->prepare(
        'SELECT COUNT(*) FROM play_results p JOIN users u ON u.id = p.user_id WHERE ' . $where
    );
    $stmt->execute($params);
    return (int)$stmt->fetchColumn();
}

function top_plays_fetch(int $limit = 25, int $offset = 0, string $search = ''): array
{
    $params = [];
    $where = 'p.rating > 0';
    if (trim($search) !== '') {
        $where .= ' AND u.username LIKE ?';
        $params[] = '%' . escape_like(trim($search)) . '%';
    }

    $stmt = app_db()->prepare(
        'SELECT p.id, p.user_id, p.chart_id, p.score, p.rating, p.data, p.created_at,
                u.username, u.username_code, u.email
         FROM play_results p
         JOIN users u ON u.id = p.user_id
         WHERE ' . $where . '
         ORDER BY p.rating DESC, p.score DESC, p.created_at DESC
         LIMIT ? OFFSET ?'
    );
    $index = 1;
    foreach ($params as $param) {
        $stmt->bindValue($index++, $param);
    }
    $stmt->bindValue($index++, max(1, $limit), PDO::PARAM_INT);
    $stmt->bindValue($index, max(0, $offset), PDO::PARAM_INT);
    $stmt->execute();

    $rows = [];
    foreach ($stmt->fetchAll() as $row) {
        $play = play_from_row($row);
        $user = user_from_row([
            'id' => $row['user_id'],
            'email' => $row['email'],
            'username' => $row['username'],
            'username_code' => $row['username_code'],
            'rating' => 0,
            'battle_rating' => 0,
            'data' => '{}',
            'created_at' => null,
            'updated_at' => null,
        ]);
        $rows[] = ['play' => $play, 'user' => $user];
    }

    $users = array_map(static fn(array $row): array => $row['user'], $rows);
    $users = ranking_attach_user_meta($users);
    foreach ($rows as $index => &$row) {
        $row['user'] = $users[$index];
    }
    unset($row);
    return $rows;
}

/* ============================ 展示辅助 ============================ */

function render_rating_plate(int|float $raw, string $size = ''): void
{
    $frame = rating_frame_of((float)$raw / rating_scale());
    $sizeClass = $size !== '' ? ' ptt-plate-' . $size : '';
    echo '<span class="ptt-plate frame-' . e($frame['key']) . $sizeClass . '">';
    echo '<span class="ptt-value">' . e(format_rating($raw)) . '</span>';
    if ((int)$frame['stars'] > 0) {
        echo '<span class="ptt-stars">' . str_repeat('★', (int)$frame['stars']) . '</span>';
    }
    echo '</span>';
}

function render_rank_badge(?int $rank, string $size = ''): void
{
    $sizeClass = $size !== '' ? ' rank-badge-' . $size : '';
    if ($rank === null || $rank <= 0) {
        echo '<span class="rank-badge is-empty' . $sizeClass . '">—</span>';
        return;
    }
    $class = match ($rank) {
        1 => 'is-top1',
        2 => 'is-top2',
        3 => 'is-top3',
        default => '',
    };
    echo '<span class="rank-badge ' . $class . $sizeClass . '"><span class="rank-hash">#</span>' . $rank . '</span>';
}

function render_user_avatar(array $user, string $class = 'avatar'): void
{
    echo user_avatar_html($user, $class);
}
