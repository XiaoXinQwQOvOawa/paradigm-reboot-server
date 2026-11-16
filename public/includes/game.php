<?php
declare(strict_types=1);

/**
 * Paradigm 数据辅助：用户 JSON、注册、密码、Rating、谱面与成绩。
 *
 * 游戏服务器的 users.data 是一个 JSON 文档；这里只读取需要的字段，
 * 修改用户时使用 JSON_SET，避免覆盖游戏写入的其它字段。
 */

/* ============================ Rating 段位 / 格式 ============================ */

/**
 * 玩家总 Rating 的存储倍率。
 * 游戏服务器 playService.updatePlayerRating 中 finalRating = floor((totalPlayRating / 50) * 100)，
 * 而单曲 rating 本身已是显示值 * 100，因此 users.rating = 显示值 * 10000。
 */
function rating_scale(): float
{
    return 10000.0;
}

/** 单曲 Rating 的存储倍率（playService.calculatePlayRating 中显示值 * 100） */
function play_rating_scale(): float
{
    return 100.0;
}

function format_rating(int|float $raw): string
{
    return number_format((float)$raw / rating_scale(), 3, '.', '');
}

function format_play_rating(int|float $raw): string
{
    return number_format((float)$raw / play_rating_scale(), 3, '.', '');
}

function rating_frames(): array
{
    static $frames = null;
    if ($frames !== null) {
        return $frames;
    }

    $configured = app_config()['rating_frames'] ?? [];
    if (!is_array($configured) || $configured === []) {
        $configured = [['key' => 'grey', 'label' => '0.000—4.999', 'min' => 0.0]];
    }

    usort($configured, static function (array $a, array $b): int {
        return (float)$b['min'] <=> (float)$a['min'];
    });

    $frames = [];
    foreach ($configured as $index => $frame) {
        $min = (float)$frame['min'];
        $stars = $min >= 16.5 ? 3 : ($min >= 15.5 ? 2 : ($min >= 14.5 ? 1 : 0));
        $frames[] = [
            'key'   => (string)$frame['key'],
            'label' => (string)$frame['label'],
            'min'   => $min,
            'max'   => $index > 0 ? (float)$configured[$index - 1]['min'] : null,
            'stars' => $stars,
        ];
    }
    return $frames;
}

function rating_frame_of(float $displayRating): array
{
    foreach (rating_frames() as $frame) {
        if ($displayRating >= $frame['min']) {
            return $frame;
        }
    }
    $frames = rating_frames();
    return $frames[count($frames) - 1];
}

function rating_frame_by_key(string $key): ?array
{
    foreach (rating_frames() as $frame) {
        if ($frame['key'] === $key) {
            return $frame;
        }
    }
    return null;
}

function rating_frame_label(array $frame): string
{
    $label = (string)($frame['label'] ?? '');
    $stars = (int)($frame['stars'] ?? 0);
    return $stars > 0 ? $label . ' ' . str_repeat('★', $stars) : $label;
}

function rating_frame_progress(float $displayRating): array
{
    $frames = rating_frames();
    $current = rating_frame_of($displayRating);
    $index = 0;
    foreach ($frames as $i => $frame) {
        if ($frame['key'] === $current['key']) {
            $index = $i;
            break;
        }
    }
    $next = $index > 0 ? $frames[$index - 1] : null;
    if ($next === null) {
        return ['current' => $current, 'next' => null, 'progress' => 1.0, 'remaining' => 0.0];
    }
    $span = max(0.0001, $next['min'] - $current['min']);
    return [
        'current'   => $current,
        'next'      => $next,
        'progress'  => max(0.0, min(1.0, ($displayRating - $current['min']) / $span)),
        'remaining' => max(0.0, $next['min'] - $displayRating),
    ];
}

/* ============================ 用户 JSON ============================ */

function user_defaults(): array
{
    return [
        'username' => '',
        'usernameCode' => 0,
        'hasSetUsername' => true,
        'email' => '',
        'passwordHash' => '',
        'rating' => 0,
        'battleRating' => 0,
        'eco' => ['ac' => 0, 'dp' => 0, 'navi' => 0],
        'style' => ['title' => 'NWelcomeBack', 'background' => 'BGDefault'],
        'owned' => ['titles' => [], 'backgrounds' => [], 'purchases' => []],
        'mailsRead' => [],
        'mailsClaimed' => [],
        'mailsFavorite' => [],
        'mailsDeleted' => [],
        'announcementsRead' => [],
        'battleBanned' => false,
        'battleBanUntil' => '1970-01-01T00:00:00.000Z',
        'currentRankSession' => '',
        'ranksResult' => [],
        'maxClearedCommonChallenge' => 0,
        'prdOnline' => false,
        'prdOnlineTime' => -1,
        'createdAt' => '1970-01-01T00:00:00.000Z',
        'updatedAt' => '1970-01-01T00:00:00.000Z',
    ];
}

function user_from_row(array $row): array
{
    $data = [];
    if (isset($row['data']) && is_string($row['data']) && $row['data'] !== '') {
        $decoded = json_decode($row['data'], true);
        if (is_array($decoded)) {
            $data = $decoded;
        }
    }

    $defaults = user_defaults();
    $eco = is_array($data['eco'] ?? null) ? array_merge($defaults['eco'], $data['eco']) : $defaults['eco'];
    $style = is_array($data['style'] ?? null) ? array_merge($defaults['style'], $data['style']) : $defaults['style'];
    $owned = is_array($data['owned'] ?? null) ? array_merge($defaults['owned'], $data['owned']) : $defaults['owned'];

    $user = array_merge($defaults, $data);
    $user['id'] = (string)($row['id'] ?? '');
    $user['email'] = (string)($row['email'] ?? '');
    $user['username'] = (string)($row['username'] ?? '');
    $user['usernameCode'] = (int)($row['username_code'] ?? 0);
    $user['username_code'] = $user['usernameCode'];
    $user['rating'] = (int)($row['rating'] ?? 0);
    $user['battleRating'] = (int)($row['battle_rating'] ?? 0);
    $user['battle_rating'] = $user['battleRating'];
    $user['created_at'] = (string)($row['created_at'] ?? '');
    $user['updated_at'] = (string)($row['updated_at'] ?? '');
    $user['eco'] = $eco;
    $user['style'] = $style;
    $user['owned'] = $owned;
    $user['hasSetUsername'] = (bool)($data['hasSetUsername'] ?? true);
    $user['display_rating'] = $user['rating'] / rating_scale();
    $user['frame'] = rating_frame_of($user['display_rating']);
    $user['qq'] = '';
    $user['is_admin'] = false;
    $user['is_banned'] = false;
    $user['ban_reason'] = '';
    $user['ban_until'] = null;
    return $user;
}

function user_find_by_id(string $id): ?array
{
    $stmt = app_db()->prepare(
        'SELECT id, email, username, username_code, rating, battle_rating, data, created_at, updated_at
         FROM users WHERE id = ? LIMIT 1'
    );
    $stmt->execute([$id]);
    $row = $stmt->fetch();
    return $row === false ? null : user_from_row($row);
}

function user_find_by_email(string $email): ?array
{
    $stmt = app_db()->prepare(
        'SELECT id, email, username, username_code, rating, battle_rating, data, created_at, updated_at
         FROM users WHERE LOWER(email) = LOWER(?) LIMIT 1'
    );
    $stmt->execute([trim($email)]);
    $row = $stmt->fetch();
    return $row === false ? null : user_from_row($row);
}

function user_find_by_username(string $username): ?array
{
    $stmt = app_db()->prepare(
        'SELECT id, email, username, username_code, rating, battle_rating, data, created_at, updated_at
         FROM users WHERE username = ? ORDER BY username_code ASC LIMIT 1'
    );
    $stmt->execute([trim($username)]);
    $row = $stmt->fetch();
    return $row === false ? null : user_from_row($row);
}

function user_count(): int
{
    return (int)app_db()->query('SELECT COUNT(*) FROM users')->fetchColumn();
}

function user_display_name(array $user): string
{
    $name = trim((string)($user['username'] ?? ''));
    return $name !== '' ? $name : '未命名玩家';
}

/** 游戏内的全服 #编号（usernameCode），按注册顺序分配，用作网站上的 UID 展示。 */
function user_uid_label(array $user): string
{
    $code = (int)($user['usernameCode'] ?? 0);
    return $code > 0 ? '#' . $code : '—';
}

/* ============================ QQ / 头像 ============================ */

function qq_from_email(string $email): string
{
    if (preg_match('/^([1-9][0-9]{4,11})@qq\.com$/i', trim($email), $match)) {
        return $match[1];
    }
    return '';
}

/** @param string[] $userIds @return array<string,string> */
function user_qq_map(array $userIds): array
{
    $ids = array_values(array_unique(array_filter($userIds, static fn($id) => is_string($id) && $id !== '')));
    if ($ids === []) {
        return [];
    }

    web_tables_init();
    $map = [];
    $placeholders = implode(',', array_fill(0, count($ids), '?'));

    $stmt = app_db()->prepare("SELECT user_id, qq FROM web_profiles WHERE user_id IN ({$placeholders})");
    $stmt->execute($ids);
    foreach ($stmt->fetchAll() as $row) {
        $qq = trim((string)$row['qq']);
        if ($qq !== '') {
            $map[(string)$row['user_id']] = $qq;
        }
    }

    $stmt = app_db()->prepare("SELECT id, email FROM users WHERE id IN ({$placeholders})");
    $stmt->execute($ids);
    foreach ($stmt->fetchAll() as $row) {
        $id = (string)$row['id'];
        if (!isset($map[$id])) {
            $qq = qq_from_email((string)$row['email']);
            if ($qq !== '') {
                $map[$id] = $qq;
            }
        }
    }
    return $map;
}

function user_qq(string $userId): string
{
    return user_qq_map([$userId])[$userId] ?? '';
}

function user_qq_bound(string $userId): string
{
    web_tables_init();
    $stmt = app_db()->prepare('SELECT qq FROM web_profiles WHERE user_id = ? LIMIT 1');
    $stmt->execute([$userId]);
    $value = $stmt->fetchColumn();
    return $value === false ? '' : trim((string)$value);
}

function user_set_qq(string $userId, string $qq): void
{
    web_tables_init();
    $qq = trim($qq);
    if ($qq === '') {
        app_db()->prepare('DELETE FROM web_profiles WHERE user_id = ?')->execute([$userId]);
        return;
    }
    app_db()->prepare(
        'INSERT INTO web_profiles (user_id, qq, updated_at) VALUES (?, ?, ?)
         ON DUPLICATE KEY UPDATE qq = VALUES(qq), updated_at = VALUES(updated_at)'
    )->execute([$userId, $qq, db_now()]);
}

function user_avatar_html(array $user, string $class = 'avatar'): string
{
    $name = (string)($user['username'] ?? '');
    $qq = (string)($user['qq'] ?? '');
    if ($qq === '') {
        return '<span class="' . e($class) . '">' . e(first_char($name)) . '</span>';
    }
    $url = 'https://q.qlogo.cn/headimg_dl?dst_uin=' . rawurlencode($qq) . '&spec=140';
    return '<span class="' . e($class) . ' avatar-qq">'
        . '<span class="avatar-letter">' . e(first_char($name)) . '</span>'
        . '<img src="' . e($url) . '" alt="" loading="lazy" referrerpolicy="no-referrer" onerror="this.remove()">'
        . '</span>';
}

/* ============================ 封禁 / 管理员 ============================ */

function user_ban_info(string $userId): ?array
{
    web_tables_init();
    $stmt = app_db()->prepare('SELECT `until`, reason FROM web_bans WHERE user_id = ? LIMIT 1');
    $stmt->execute([$userId]);
    $row = $stmt->fetch();
    if ($row === false) {
        return null;
    }
    $until = $row['until'] !== null && $row['until'] !== '' ? (string)$row['until'] : null;
    $untilTs = $until !== null ? db_time_to_ts($until) : false;
    $active = $until === null || ($untilTs !== false && $untilTs > time());
    return [
        'until'  => $until,
        'reason' => (string)($row['reason'] ?? ''),
        'active' => $active,
    ];
}

function user_ban_message(string $userId): ?string
{
    $info = user_ban_info($userId);
    if ($info === null || !$info['active']) {
        return null;
    }
    $reason = $info['reason'] !== '' ? '：' . $info['reason'] : '';
    if ($info['until'] !== null) {
        return '账号已被封禁至 ' . format_dt($info['until']) . $reason;
    }
    return '账号已被永久封禁' . $reason;
}

function user_is_admin(array $user): bool
{
    $config = app_config();
    $emails = $config['admin_emails'] ?? [];
    if (is_string($emails)) {
        $emails = preg_split('/[,;]+/', $emails) ?: [];
    }
    $email = strtolower((string)($user['email'] ?? ''));
    foreach ($emails as $adminEmail) {
        if (is_string($adminEmail) && strtolower(trim($adminEmail)) === $email && $email !== '') {
            return true;
        }
    }

    $adminUids = $config['admin_uids'] ?? [];
    if (is_string($adminUids)) {
        $adminUids = preg_split('/[,;]+/', $adminUids) ?: [];
    }
    $usernameCode = (int)($user['usernameCode'] ?? 0);
    foreach ($adminUids as $adminUid) {
        if ((int)$adminUid === $usernameCode && $usernameCode > 0) {
            return true;
        }
    }

    web_tables_init();
    $stmt = app_db()->prepare('SELECT 1 FROM web_admins WHERE user_id = ? LIMIT 1');
    $stmt->execute([(string)$user['id']]);
    return $stmt->fetch() !== false;
}

/* ============================ 注册 / 密码 / 用户名 ============================ */

/** 全服下一个 UID，按注册顺序递增（username_code 是 AUTO_INCREMENT）。 */
function user_next_uid_code(PDO $db): int
{
    $row = $db->query(
        "SELECT AUTO_INCREMENT AS next_code FROM information_schema.TABLES
         WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'users'"
    )->fetch();
    $code = (int)($row['next_code'] ?? 0);
    if ($code > 0) {
        return $code;
    }
    return (int)$db->query('SELECT COALESCE(MAX(username_code), 0) + 1 FROM users')->fetchColumn();
}

function user_is_duplicate_uid_code(Throwable $error): bool
{
    return $error instanceof PDOException
        && (int)($error->errorInfo[1] ?? 0) === 1062
        && str_contains((string)($error->errorInfo[2] ?? $error->getMessage()), 'uq_users_username_code');
}

function user_create(string $email, string $password): array
{
    $email = trim($email);
    if (user_find_by_email($email) !== null) {
        return [false, '该邮箱已被注册', null];
    }

    $config = app_config();
    $db = app_db();
    $id = bin2hex(random_bytes(12));
    $now = db_now();
    $iso = date('c');
    $hash = password_hash($password, PASSWORD_BCRYPT);

    try {
        $db->beginTransaction();

        $data = [];
        for ($attempt = 0; $attempt < 5; $attempt++) {
            // Another registration may take the same AUTO_INCREMENT value;
            // the UNIQUE key rejects it and we retry with the next number.
            $code = user_next_uid_code($db);

            $data = [
                'username' => '',
                'usernameCode' => $code,
                'hasSetUsername' => false,
                'email' => $email,
                'passwordHash' => $hash,
                'rating' => 0,
                'battleRating' => 0,
                'eco' => [
                    'ac' => (int)($config['default_ac'] ?? 0),
                    'dp' => (int)($config['default_dp'] ?? 0),
                    'navi' => (int)($config['default_navi'] ?? 0),
                ],
                'style' => ['title' => 'NWelcomeBack', 'background' => 'BGDefault'],
                'owned' => [
                    'titles' => [],
                    'backgrounds' => [['id' => 'BGDefault', 'acquiredAt' => $iso, 'new' => false]],
                    'purchases' => [],
                ],
                'mailsRead' => [],
                'mailsClaimed' => [],
                'mailsFavorite' => [],
                'mailsDeleted' => [],
                'announcementsRead' => [],
                'battleBanned' => false,
                'battleBanUntil' => '1970-01-01T00:00:00.000Z',
                'currentRankSession' => '',
                'ranksResult' => [],
                'maxClearedCommonChallenge' => 0,
                'prdOnline' => false,
                'prdOnlineTime' => -1,
                'createdAt' => $iso,
                'updatedAt' => $iso,
            ];

            try {
                $stmt = $db->prepare(
                    'INSERT INTO users (id, email, username, username_code, rating, battle_rating, data, created_at, updated_at)
                     VALUES (?, ?, ?, ?, 0, 0, ?, ?, ?)'
                );
                $stmt->execute([
                    $id,
                    $email,
                    '',
                    $code,
                    json_encode($data, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES),
                    $now,
                    $now,
                ]);
                break;
            } catch (PDOException $error) {
                if (!user_is_duplicate_uid_code($error) || $attempt === 4) {
                    throw $error;
                }
            }
        }

        $db->commit();
        return [true, null, $id];
    } catch (Throwable $error) {
        if ($db->inTransaction()) {
            $db->rollBack();
        }
        error_log('user_create failed: ' . $error->getMessage());
        return [false, '注册失败，请稍后重试', null];
    }
}

function user_check_password(array $user, string $password): bool
{
    $hash = (string)($user['passwordHash'] ?? '');
    if ($hash === '') {
        return false;
    }
    if (password_verify($password, $hash)) {
        return true;
    }
    // Some bcrypt implementations emit $2b$; PHP's password_verify expects
    // $2y$ on older releases. The digest is identical, only the prefix differs.
    if (str_starts_with($hash, '$2b$')) {
        return password_verify($password, '$2y$' . substr($hash, 4));
    }
    return false;
}

function user_set_password(string $userId, string $password): void
{
    $hash = password_hash($password, PASSWORD_BCRYPT);
    $stmt = app_db()->prepare(
        "UPDATE users SET data = JSON_SET(data, '$.passwordHash', ?), updated_at = ? WHERE id = ?"
    );
    $stmt->execute([$hash, db_now(), $userId]);

    // A password change invalidates any outstanding reset links.
    try {
        web_tables_init();
        app_db()->prepare(
            'UPDATE web_password_resets SET used_at = ? WHERE user_id = ? AND used_at IS NULL'
        )->execute([db_now(), $userId]);
    } catch (Throwable $ignored) {
    }
}

/**
 * 设置用户名；UID 在注册时按顺序分配，改名不会重新编号。
 *
 * @return array{0: bool, 1: string, 2?: int}
 */
function user_set_username(string $userId, string $username): array
{
    $username = trim($username);
    if ($username === '' || (function_exists('mb_strlen') ? mb_strlen($username) : strlen($username)) > 32) {
        return [false, '用户名长度需为 1-32 个字符'];
    }

    $db = app_db();
    try {
        $db->beginTransaction();

        $stmt = $db->prepare('SELECT username_code FROM users WHERE id = ?');
        $stmt->execute([$userId]);
        $row = $stmt->fetch();
        if ($row === false) {
            $db->rollBack();
            return [false, '该用户不存在'];
        }
        $code = (int)($row['username_code'] ?? 0);

        $stmt = $db->prepare(
            "UPDATE users
             SET username = ?, data = JSON_SET(data, '$.hasSetUsername', true), updated_at = ?
             WHERE id = ?"
        );
        $stmt->execute([$username, db_now(), $userId]);

        $db->commit();
        return [true, '用户名已更新为 ' . $username . '，UID #' . $code, $code];
    } catch (Throwable $error) {
        if ($db->inTransaction()) {
            $db->rollBack();
        }
        return [false, '用户名保存失败，请稍后重试'];
    }
}

function user_set_economy(string $userId, int $ac, int $dp, int $navi): void
{
    $stmt = app_db()->prepare(
        "UPDATE users
         SET data = JSON_SET(data,
                 '$.eco.ac', CAST(? AS SIGNED),
                 '$.eco.dp', CAST(? AS SIGNED),
                 '$.eco.navi', CAST(? AS SIGNED)),
             updated_at = ?
         WHERE id = ?"
    );
    $stmt->bindValue(1, max(0, $ac), PDO::PARAM_INT);
    $stmt->bindValue(2, max(0, $dp), PDO::PARAM_INT);
    $stmt->bindValue(3, max(0, $navi), PDO::PARAM_INT);
    $stmt->bindValue(4, db_now());
    $stmt->bindValue(5, $userId);
    $stmt->execute();
}

function user_delete(string $userId): bool
{
    $user = user_find_by_id($userId);
    if ($user === null) {
        return false;
    }

    web_tables_init();
    $db = app_db();
    try {
        $db->beginTransaction();
        foreach ([
            'user_saves',
            'play_results',
            'rank_plays',
            'battle_participations',
            'rating_history',
            'web_profiles',
            'web_bans',
            'web_admins',
            'web_notification_reads',
            'web_password_resets',
        ] as $table) {
            $db->prepare("DELETE FROM `{$table}` WHERE user_id = ?")->execute([$userId]);
        }
        $db->prepare('DELETE FROM verifies WHERE email = ?')->execute([(string)$user['email']]);
        $db->prepare('UPDATE web_invites SET used_by = NULL, used_at = NULL WHERE used_by = ?')->execute([$userId]);
        $db->prepare('UPDATE web_invites SET created_by = NULL WHERE created_by = ?')->execute([$userId]);
        $db->prepare('UPDATE web_notifications SET created_by = NULL WHERE created_by = ?')->execute([$userId]);
        $db->prepare('DELETE FROM users WHERE id = ?')->execute([$userId]);
        $db->commit();
        return true;
    } catch (Throwable $error) {
        if ($db->inTransaction()) {
            $db->rollBack();
        }
        return false;
    }
}

/* ============================ 谱面 / 成绩 ============================ */

function load_songs(): array
{
    static $songs = null;
    static $mtime = 0;
    if ($songs !== null) {
        return $songs;
    }

    $config = app_config();
    $dir = (string)($config['game_data_dir'] ?? (dirname(__DIR__, 2) . '/data'));
    $file = rtrim($dir, '/\\') . DIRECTORY_SEPARATOR . 'songs.json';
    if (!is_file($file)) {
        return $songs = [];
    }
    $current = (int)filemtime($file);
    if ($songs !== null && $current === $mtime) {
        return $songs;
    }
    $decoded = json_decode((string)file_get_contents($file), true);
    $songs = is_array($decoded) ? $decoded : [];
    $mtime = $current;
    return $songs;
}

function chart_info(string $chartId): array
{
    $parts = explode('/', $chartId);
    $prefix = $parts[0] ?? '';
    $songName = $parts[1] ?? '';
    $difficulty = $parts[2] ?? '';
    $songId = $prefix . '/' . $songName;

    $song = null;
    foreach (load_songs() as $item) {
        if ((string)($item['songId'] ?? '') === $songId) {
            $song = $item;
            break;
        }
    }

    $constant = null;
    if ($song !== null && isset($song['charts'][$difficulty]) && is_numeric($song['charts'][$difficulty])) {
        $constant = (float)$song['charts'][$difficulty];
    }
    $version = $song['version'] ?? ['x' => 0, 'y' => 0, 'z' => 0];
    $versionX = (int)($version['x'] ?? 0);
    $versionY = (int)($version['y'] ?? 0);

    return [
        'found' => $song !== null,
        'songId' => $songId,
        'title' => (string)($song['title'] ?? ($songName !== '' ? $songName : '未知曲目')),
        'composer' => (string)($song['composer'] ?? ''),
        'illustrator' => (string)($song['illustrator'] ?? ''),
        'difficulty' => $difficulty,
        'difficulty_label' => difficulty_label($difficulty),
        'constant' => $constant,
        // Songs from the current major version (4.0.0 and later) count toward
        // B15; older songs go to B35.
        'season' => $versionX >= 4,
        'version_x' => $versionX,
        'version_y' => $versionY,
    ];
}

function difficulty_label(string $difficulty): string
{
    return match (strtolower($difficulty)) {
        'detected' => 'Detected',
        'invaded' => 'Invaded',
        'massive' => 'Massive',
        'reboot' => 'Reboot',
        default => $difficulty,
    };
}

function constant_label(?float $constant): string
{
    return $constant === null ? '—' : number_format($constant, 1, '.', '');
}

function play_from_row(array $row): array
{
    $data = [];
    if (isset($row['data']) && is_string($row['data']) && $row['data'] !== '') {
        $decoded = json_decode($row['data'], true);
        if (is_array($decoded)) {
            $data = $decoded;
        }
    }
    $play = [
        'id' => (string)($row['id'] ?? ''),
        'user_id' => (string)($row['user_id'] ?? ''),
        'chart_id' => (string)($row['chart_id'] ?? ''),
        'score' => (int)($row['score'] ?? 0),
        'rating' => (int)($row['rating'] ?? 0),
        'grade' => (int)($data['grade'] ?? 0),
        'combo' => (int)($data['combo'] ?? 0),
        'max_combo' => (int)($data['maxCombo'] ?? 0),
        'stats' => [
            'decrypted' => (int)($data['stats']['decrypted'] ?? 0),
            'decrypted_plus' => (int)($data['stats']['decrypted_plus'] ?? 0),
            'received' => (int)($data['stats']['received'] ?? 0),
            'lost' => (int)($data['stats']['lost'] ?? 0),
        ],
        'created_at' => (string)($row['created_at'] ?? ''),
    ];
    $play['chart'] = chart_info($play['chart_id']);
    $play['chart_id_value'] = $play['chart_id'];
    $play['play_rating'] = format_play_rating($play['rating']);
    $play['score_text'] = format_number($play['score']);
    return $play;
}

/** @return array<int,array<string,mixed>> 每个谱面最高分，按单曲 Rating 降序 */
function play_best(string $userId): array
{
    $stmt = app_db()->prepare(
        'SELECT id, user_id, chart_id, score, rating, data, created_at
         FROM play_results WHERE user_id = ?
         ORDER BY score DESC, created_at DESC'
    );
    $stmt->execute([$userId]);

    $seen = [];
    $best = [];
    foreach ($stmt->fetchAll() as $row) {
        $chartId = (string)$row['chart_id'];
        if (isset($seen[$chartId])) {
            continue;
        }
        $seen[$chartId] = true;
        $best[] = play_from_row($row);
    }

    usort($best, static function (array $a, array $b): int {
        return ($b['rating'] <=> $a['rating']) ?: ($b['score'] <=> $a['score']);
    });
    return $best;
}

function play_recent(string $userId, int $limit = 20): array
{
    $stmt = app_db()->prepare(
        'SELECT id, user_id, chart_id, score, rating, data, created_at
         FROM play_results WHERE user_id = ?
         ORDER BY created_at DESC, id DESC LIMIT ?'
    );
    $stmt->bindValue(1, $userId);
    $stmt->bindValue(2, max(1, $limit), PDO::PARAM_INT);
    $stmt->execute();
    return array_map('play_from_row', $stmt->fetchAll());
}

function play_stats(string $userId): array
{
    $stmt = app_db()->prepare(
        'SELECT COUNT(*) AS total_plays, COUNT(DISTINCT chart_id) AS total_charts, MAX(rating) AS best_rating
         FROM play_results WHERE user_id = ?'
    );
    $stmt->execute([$userId]);
    $row = $stmt->fetch() ?: [];
    return [
        'total_plays' => (int)($row['total_plays'] ?? 0),
        'total_charts' => (int)($row['total_charts'] ?? 0),
        'best_rating' => (int)($row['best_rating'] ?? 0),
    ];
}

/* ============================ Rating 计算 / 历史 ============================ */

function rating_history_insert(string $userId, int $rating): void
{
    web_tables_init();
    $stmt = app_db()->prepare(
        'INSERT INTO rating_history (id, user_id, rating, created_at) VALUES (?, ?, ?, ?)'
    );
    $stmt->execute([bin2hex(random_bytes(12)), $userId, $rating, db_now()]);
}

function rating_history_ensure(array $user): void
{
    web_tables_init();
    $stmt = app_db()->prepare('SELECT 1 FROM rating_history WHERE user_id = ? LIMIT 1');
    $stmt->execute([(string)$user['id']]);
    if ($stmt->fetch() === false && (int)$user['rating'] > 0) {
        rating_history_insert((string)$user['id'], (int)$user['rating']);
    }
}

/** @return array<int,array{0:int,1:float}> */
function rating_history_load(string $userId, int $limit = 20000): array
{
    web_tables_init();
    $stmt = app_db()->prepare(
        'SELECT rating, created_at FROM rating_history WHERE user_id = ?
         ORDER BY created_at ASC, id ASC LIMIT ?'
    );
    $stmt->bindValue(1, $userId);
    $stmt->bindValue(2, max(1, $limit), PDO::PARAM_INT);
    $stmt->execute();

    $points = [];
    foreach ($stmt->fetchAll() as $row) {
        $time = db_time_to_ts($row['created_at']);
        if ($time === false) {
            continue;
        }
        $points[] = [$time * 1000, (int)$row['rating'] / rating_scale()];
    }
    return $points;
}

/**
 * 与游戏服务器 playService.updatePlayerRating 一致的 Rating 计算：
 * 每个谱面取最高分，最新赛季取 15 首 + 其它取 35 首，平均值。
 */
function recalculate_user_rating(string $userId): int
{
    @set_time_limit(0);

    $stmt = app_db()->prepare('SELECT rating FROM users WHERE id = ? LIMIT 1');
    $stmt->execute([$userId]);
    $previous = (int)($stmt->fetchColumn() ?: 0);

    // Never zero a player's rating just because the song catalogue could not
    // be loaded (e.g. public/ was deployed without ../data).
    if (load_songs() === []) {
        return $previous;
    }

    $stmt = app_db()->prepare(
        'SELECT chart_id, score, rating FROM play_results WHERE user_id = ?
         ORDER BY score DESC, created_at DESC'
    );
    $stmt->execute([$userId]);

    $seen = [];
    $season = [];
    $other = [];
    foreach ($stmt->fetchAll() as $row) {
        $chartId = (string)$row['chart_id'];
        if (isset($seen[$chartId])) {
            continue;
        }
        $seen[$chartId] = true;
        $info = chart_info($chartId);
        if (!$info['found']) {
            continue;
        }
        $rating = (int)$row['rating'];
        if ($info['season']) {
            $season[] = $rating;
        } else {
            $other[] = $rating;
        }
    }

    rsort($season);
    rsort($other);
    $selected = array_merge(array_slice($season, 0, 15), array_slice($other, 0, 35));
    $total = array_sum($selected);
    $rating = (int)floor(($total / 50) * 100);

    $stmt = app_db()->prepare('UPDATE users SET rating = ?, updated_at = ? WHERE id = ?');
    $stmt->execute([$rating, db_now(), $userId]);

    if ($rating !== $previous) {
        rating_history_insert($userId, $rating);
    }
    return $rating;
}

function delete_play(string $playId, string $userId): bool
{
    $stmt = app_db()->prepare('DELETE FROM play_results WHERE id = ? AND user_id = ?');
    $stmt->execute([$playId, $userId]);
    if ($stmt->rowCount() === 0) {
        return false;
    }
    recalculate_user_rating($userId);
    return true;
}
