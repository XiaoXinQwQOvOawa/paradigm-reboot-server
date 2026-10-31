<?php
declare(strict_types=1);

/**
 * AJAX：把网站通知全部标记为已读。
 */

require_once __DIR__ . '/../includes/bootstrap.php';
require_once __DIR__ . '/../includes/auth.php';
require_once __DIR__ . '/../includes/notification.php';

header('Content-Type: application/json; charset=utf-8');

if (($_SERVER['REQUEST_METHOD'] ?? 'GET') !== 'POST') {
    json_out(['ok' => false, 'message' => '请求方式错误']);
}

$user = current_user();
if ($user === null) {
    json_out(['ok' => false, 'message' => '请先登录'], 401);
}
if (!csrf_check()) {
    json_out(['ok' => false, 'message' => '会话已过期，请刷新页面'], 403);
}

notification_mark_read((string)$user['id']);
json_out(['ok' => true, 'message' => '通知已全部标记为已读']);
