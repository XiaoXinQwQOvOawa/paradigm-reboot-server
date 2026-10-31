<?php
declare(strict_types=1);

/**
 * 网站通知（管理员公告）。
 */

require_once __DIR__ . '/bootstrap.php';

function notification_list_for_user(string $userId, int $limit = 10): array
{
    web_tables_init();
    try {
        $stmt = app_db()->prepare(
            'SELECT n.id, n.title, n.body, n.created_at,
                    CASE WHEN r.user_id IS NULL THEN 0 ELSE 1 END AS is_read
             FROM web_notifications n
             LEFT JOIN web_notification_reads r
                    ON r.notification_id = n.id AND r.user_id = ?
             WHERE n.is_active = 1
             ORDER BY n.created_at DESC, n.id DESC
             LIMIT ?'
        );
        $stmt->bindValue(1, $userId);
        $stmt->bindValue(2, max(1, $limit), PDO::PARAM_INT);
        $stmt->execute();
        return $stmt->fetchAll();
    } catch (Throwable $error) {
        return [];
    }
}

function notification_unread_count(string $userId): int
{
    web_tables_init();
    try {
        $stmt = app_db()->prepare(
            'SELECT COUNT(*)
             FROM web_notifications n
             LEFT JOIN web_notification_reads r
                    ON r.notification_id = n.id AND r.user_id = ?
             WHERE n.is_active = 1 AND r.user_id IS NULL'
        );
        $stmt->execute([$userId]);
        return (int)$stmt->fetchColumn();
    } catch (Throwable $error) {
        return 0;
    }
}

function notification_mark_read(string $userId): int
{
    web_tables_init();
    $stmt = app_db()->prepare(
        'INSERT IGNORE INTO web_notification_reads (notification_id, user_id, read_at)
         SELECT id, ?, ? FROM web_notifications WHERE is_active = 1'
    );
    $stmt->execute([$userId, db_now()]);
    return $stmt->rowCount();
}

/**
 * @return array{0: bool, 1: string}
 */
function notification_create(string $title, string $body, string $createdBy): array
{
    $title = trim($title);
    $body = trim($body);
    $titleLen = function_exists('mb_strlen') ? mb_strlen($title) : strlen($title);
    $bodyLen = function_exists('mb_strlen') ? mb_strlen($body) : strlen($body);

    if ($titleLen < 1 || $titleLen > 60) {
        return [false, '通知标题需为 1-60 个字符'];
    }
    if ($bodyLen < 1 || $bodyLen > 1000) {
        return [false, '通知内容需为 1-1000 个字符'];
    }

    web_tables_init();
    try {
        app_db()->prepare(
            'INSERT INTO web_notifications (title, body, created_by, created_at, is_active)
             VALUES (?, ?, ?, ?, 1)'
        )->execute([$title, $body, $createdBy, db_now()]);
    } catch (Throwable $error) {
        return [false, '通知发布失败，请稍后重试'];
    }
    return [true, '通知已发布'];
}

function notification_delete(int $id): bool
{
    web_tables_init();
    $db = app_db();
    try {
        $db->beginTransaction();
        $db->prepare('DELETE FROM web_notification_reads WHERE notification_id = ?')->execute([$id]);
        $stmt = $db->prepare('DELETE FROM web_notifications WHERE id = ?');
        $stmt->execute([$id]);
        $db->commit();
        return $stmt->rowCount() === 1;
    } catch (Throwable $error) {
        if ($db->inTransaction()) {
            $db->rollBack();
        }
        return false;
    }
}

function notification_set_active(int $id, bool $active): bool
{
    web_tables_init();
    $stmt = app_db()->prepare('UPDATE web_notifications SET is_active = ? WHERE id = ?');
    $stmt->execute([$active ? 1 : 0, $id]);
    return $stmt->rowCount() === 1;
}

function notification_admin_count(): int
{
    web_tables_init();
    return (int)app_db()->query('SELECT COUNT(*) FROM web_notifications')->fetchColumn();
}

function notification_active_count(): int
{
    web_tables_init();
    return (int)app_db()->query('SELECT COUNT(*) FROM web_notifications WHERE is_active = 1')->fetchColumn();
}

function notification_admin_list(int $limit = 20, int $offset = 0): array
{
    web_tables_init();
    try {
        $stmt = app_db()->prepare(
            'SELECT n.id, n.title, n.body, n.created_by, n.created_at, n.is_active,
                    u.username AS creator_name, u.username_code AS creator_code,
                    (SELECT COUNT(*) FROM web_notification_reads r WHERE r.notification_id = n.id) AS read_count
             FROM web_notifications n
             LEFT JOIN users u ON u.id = n.created_by
             ORDER BY n.created_at DESC, n.id DESC
             LIMIT ? OFFSET ?'
        );
        $stmt->bindValue(1, max(1, $limit), PDO::PARAM_INT);
        $stmt->bindValue(2, max(0, $offset), PDO::PARAM_INT);
        $stmt->execute();
        return $stmt->fetchAll();
    } catch (Throwable $error) {
        return [];
    }
}
