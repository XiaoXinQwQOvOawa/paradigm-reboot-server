<?php
declare(strict_types=1);

/**
 * 网站注册邀请码（MySQL）。
 */

require_once __DIR__ . '/bootstrap.php';

function invite_generate_one(): string
{
    $chars = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';
    $max = strlen($chars) - 1;
    $code = '';
    for ($i = 0; $i < 12; $i++) {
        $code .= $chars[random_int(0, $max)];
    }
    return $code;
}

/**
 * @return array{0: bool, 1: string}
 */
function invite_batch_generate(int $count, ?string $createdBy, string $note = ''): array
{
    if ($count < 1 || $count > 500) {
        return [false, '生成数量需在 1-500 之间'];
    }

    $note = trim($note);
    if (function_exists('mb_substr')) {
        $note = mb_substr($note, 0, 100, 'UTF-8');
    } else {
        $note = substr($note, 0, 100);
    }

    web_tables_init();
    $db = app_db();
    $created = 0;

    try {
        $db->beginTransaction();
        $stmt = $db->prepare(
            'INSERT IGNORE INTO web_invites (code, note, created_at, created_by) VALUES (?, ?, ?, ?)'
        );
        $attempts = 0;
        while ($created < $count && $attempts < $count * 20 + 50) {
            $attempts++;
            $stmt->execute([invite_generate_one(), $note, db_now(), $createdBy]);
            if ($stmt->rowCount() === 1) {
                $created++;
            }
        }
        $db->commit();
    } catch (Throwable $error) {
        if ($db->inTransaction()) {
            $db->rollBack();
        }
        return [false, '生成失败，请稍后重试'];
    }

    return $created > 0
        ? [true, "成功生成 {$created} 个邀请码"]
        : [false, '生成失败，请重试'];
}

/**
 * @return array{0: bool, 1: string}
 */
function invite_batch_delete(string $codesRaw): array
{
    $codes = array_values(array_filter(array_map(static function (string $code): string {
        return strtoupper(trim($code));
    }, preg_split('/[\s,]+/', $codesRaw) ?: []), static fn(string $code): bool => $code !== ''));

    if ($codes === []) {
        return [false, '请填写要删除的邀请码'];
    }
    if (count($codes) > 500) {
        return [false, '一次最多删除 500 个邀请码'];
    }

    web_tables_init();
    try {
        $placeholders = implode(',', array_fill(0, count($codes), '?'));
        $stmt = app_db()->prepare("DELETE FROM web_invites WHERE code IN ({$placeholders})");
        $stmt->execute($codes);
        return [true, '已删除 ' . $stmt->rowCount() . ' 个邀请码'];
    } catch (Throwable $error) {
        return [false, '删除失败，请稍后重试'];
    }
}

function invite_count(string $status = 'all'): int
{
    web_tables_init();
    $sql = 'SELECT COUNT(*) FROM web_invites';
    if ($status === 'unused') {
        $sql .= ' WHERE used_by IS NULL';
    } elseif ($status === 'used') {
        $sql .= ' WHERE used_by IS NOT NULL';
    }
    return (int)app_db()->query($sql)->fetchColumn();
}

function invite_list(string $status = 'all', int $limit = -1, int $offset = 0): array
{
    web_tables_init();
    $sql = 'SELECT i.code, i.note, i.created_at, i.created_by, i.used_by, i.used_at,
                   u.username AS used_by_name, u.username_code AS used_by_code
            FROM web_invites i
            LEFT JOIN users u ON u.id = i.used_by';
    if ($status === 'unused') {
        $sql .= ' WHERE i.used_by IS NULL';
    } elseif ($status === 'used') {
        $sql .= ' WHERE i.used_by IS NOT NULL';
    }
    $sql .= ' ORDER BY i.created_at DESC, i.code';

    if ($limit >= 0) {
        $sql .= ' LIMIT ? OFFSET ?';
    }

    $stmt = app_db()->prepare($sql);
    if ($limit >= 0) {
        $stmt->bindValue(1, max(1, $limit), PDO::PARAM_INT);
        $stmt->bindValue(2, max(0, $offset), PDO::PARAM_INT);
    }
    $stmt->execute();
    return $stmt->fetchAll();
}

function invite_find_available(string $code): bool
{
    web_tables_init();
    $stmt = app_db()->prepare('SELECT 1 FROM web_invites WHERE code = ? AND used_by IS NULL LIMIT 1');
    $stmt->execute([strtoupper(trim($code))]);
    return $stmt->fetch() !== false;
}

/**
 * @return array{0: bool, 1: ?string}
 */
function invite_claim(string $code, string $userId): array
{
    web_tables_init();
    $stmt = app_db()->prepare(
        'UPDATE web_invites SET used_by = ?, used_at = ? WHERE code = ? AND used_by IS NULL'
    );
    $stmt->execute([$userId, db_now(), strtoupper(trim($code))]);
    if ($stmt->rowCount() !== 1) {
        return [false, '邀请码已被占用，请刷新后重试'];
    }
    return [true, null];
}
