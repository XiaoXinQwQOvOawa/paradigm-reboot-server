<?php
declare(strict_types=1);

/**
 * 网站密码重置（MySQL + Resend）。
 */

require_once __DIR__ . '/bootstrap.php';
require_once __DIR__ . '/mailer.php';

const PASSWORD_RESET_GENERIC_MESSAGE = '如果该邮箱已注册，我们已发送密码重置邮件，请查收（也请检查垃圾箱）。';

/**
 * @return array{0: bool, 1: string}
 */
function password_reset_request(string $email): array
{
    $email = trim($email);
    $emailLen = function_exists('mb_strlen') ? mb_strlen($email) : strlen($email);
    if ($emailLen < 4 || $emailLen > 255 || !str_contains($email, '@') || !str_contains($email, '.')) {
        return [false, '邮箱格式不正确'];
    }

    $user = user_find_by_email($email);
    if ($user === null) {
        return [true, PASSWORD_RESET_GENERIC_MESSAGE];
    }
    if (user_ban_message((string)$user['id']) !== null) {
        return [true, PASSWORD_RESET_GENERIC_MESSAGE];
    }

    web_tables_init();
    $config = app_config();
    $ttl = max(300, (int)($config['password_reset_ttl'] ?? 1800));
    $cooldown = max(0, (int)($config['password_reset_cooldown'] ?? 300));
    $now = time();
    $userId = (string)$user['id'];

    $db = app_db();
    try {
        $stmt = $db->prepare(
            'SELECT created_at FROM web_password_resets WHERE user_id = ? AND used_at IS NULL ORDER BY id DESC LIMIT 1'
        );
        $stmt->execute([$userId]);
        $last = $stmt->fetchColumn();
        $lastTs = $last !== false ? db_time_to_ts($last) : false;
        if ($lastTs !== false && $now - $lastTs < $cooldown) {
            return [true, PASSWORD_RESET_GENERIC_MESSAGE];
        }

        $db->prepare(
            'DELETE FROM web_password_resets WHERE expires_at < ? OR (used_at IS NOT NULL AND used_at < ?)'
        )->execute([date('Y-m-d H:i:s', $now - 86400), date('Y-m-d H:i:s', $now - 86400)]);

        $db->prepare('UPDATE web_password_resets SET used_at = ? WHERE user_id = ? AND used_at IS NULL')
            ->execute([db_now(), $userId]);

        $token = bin2hex(random_bytes(32));
        $stmt = $db->prepare(
            'INSERT INTO web_password_resets (user_id, token_hash, created_at, expires_at, used_at)
             VALUES (?, ?, ?, ?, NULL)'
        );
        $stmt->execute([
            $userId,
            hash('sha256', $token),
            db_now(),
            date('Y-m-d H:i:s', $now + $ttl),
        ]);
    } catch (Throwable $error) {
        return [false, '重置请求保存失败，请稍后重试'];
    }

    $link = app_absolute_url('reset-password.php?token=' . rawurlencode($token));
    $name = user_display_name($user);
    $text = $name . "，你好：\n\n"
        . "我们收到了重置你的网站登录密码的请求。\n"
        . "请在 " . max(1, intdiv($ttl, 60)) . " 分钟内打开下面的链接设置新密码（只能使用一次）：\n"
        . $link . "\n\n"
        . "如果不是你本人操作，请忽略这封邮件，你的密码不会被修改。";
    $html = password_reset_mail_html($name, $link, $ttl);
    [$ok, $error] = resend_send($email, 'Paradigm Reboot Server - 密码重置', $text, $html);

    if (!$ok) {
        try {
            app_db()->prepare('DELETE FROM web_password_resets WHERE token_hash = ?')
                ->execute([hash('sha256', $token)]);
        } catch (Throwable $ignored) {
        }
        return [false, '重置邮件发送失败，请稍后重试或联系管理员'];
    }

    return [true, PASSWORD_RESET_GENERIC_MESSAGE];
}

function password_reset_find(string $token): ?array
{
    $token = trim($token);
    if (!preg_match('/^[a-f0-9]{64}$/', $token)) {
        return null;
    }

    web_tables_init();
    try {
        $stmt = app_db()->prepare(
            'SELECT r.id, r.user_id, r.expires_at, r.used_at,
                    u.username, u.username_code, u.email
             FROM web_password_resets r
             JOIN users u ON u.id = r.user_id
             WHERE r.token_hash = ? AND r.used_at IS NULL AND r.expires_at >= ?
             LIMIT 1'
        );
        $stmt->execute([hash('sha256', $token), db_now()]);
        $row = $stmt->fetch();
        return $row === false ? null : $row;
    } catch (Throwable $error) {
        return null;
    }
}

/**
 * @return array{0: bool, 1: string|int}
 */
function password_reset_complete(string $token, string $password)
{
    $row = password_reset_find($token);
    if ($row === null) {
        return [false, '重置链接无效或已过期，请重新申请'];
    }

    $userId = (string)$row['user_id'];
    if (user_ban_message($userId) !== null) {
        return [false, '该账号已被封禁，无法重置密码'];
    }
    if (strlen($password) < 8 || strlen($password) > 32) {
        return [false, '密码长度需为 8-32 个字符'];
    }

    $db = app_db();
    try {
        $db->beginTransaction();

        $stmt = $db->prepare('UPDATE web_password_resets SET used_at = ? WHERE id = ? AND used_at IS NULL');
        $stmt->execute([db_now(), (int)$row['id']]);
        if ($stmt->rowCount() !== 1) {
            $db->rollBack();
            return [false, '重置链接已失效，请重新申请'];
        }

        $db->prepare('UPDATE web_password_resets SET used_at = ? WHERE user_id = ? AND used_at IS NULL')
            ->execute([db_now(), $userId]);

        $db->commit();
    } catch (Throwable $error) {
        if ($db->inTransaction()) {
            $db->rollBack();
        }
        return [false, '密码重置失败，请稍后重试'];
    }

    try {
        user_set_password($userId, $password);
    } catch (Throwable $error) {
        return [false, '密码重置失败，请稍后重试'];
    }

    return [true, $userId];
}
