<?php
declare(strict_types=1);

/**
 * AJAX：发送注册邮箱验证码。
 */

require_once __DIR__ . '/../includes/bootstrap.php';
require_once __DIR__ . '/../includes/auth.php';
require_once __DIR__ . '/../includes/mailer.php';

header('Content-Type: application/json; charset=utf-8');

if (($_SERVER['REQUEST_METHOD'] ?? 'GET') !== 'POST') {
    json_out(['ok' => false, 'message' => '请求方式错误']);
}
if (!csrf_check()) {
    json_out(['ok' => false, 'message' => '会话已过期，请刷新页面后重试']);
}

$email = post_string('email');
$emailLen = function_exists('mb_strlen') ? mb_strlen($email) : strlen($email);
if ($emailLen < 4 || $emailLen > 255 || !str_contains($email, '@') || !str_contains($email, '.')) {
    json_out(['ok' => false, 'message' => '邮箱格式不正确']);
}

try {
    if (user_find_by_email($email) !== null) {
        json_out(['ok' => false, 'message' => '该邮箱已被注册，请直接登录']);
    }
} catch (Throwable $error) {
    json_out(['ok' => false, 'message' => '数据库不可用，请稍后重试']);
}

$config = app_config();
$ttl = (int)($config['email']['code_ttl'] ?? 600) ?: 600;
$cooldown = (int)($config['email']['resend_cooldown'] ?? 60) ?: 60;
$dailyLimit = (int)($config['email']['daily_limit'] ?? 20) ?: 20;

app_session_start();
$now = time();

$last = $_SESSION['code_send_last'] ?? null;
if (is_array($last) && (string)($last['email'] ?? '') === $email) {
    $wait = (int)($last['ts'] ?? 0) + $cooldown - $now;
    if ($wait > 0) {
        json_out(['ok' => false, 'message' => '发送过于频繁，请 ' . $wait . ' 秒后再试']);
    }
}

$dayKey = date('Y-m-d');
$daily = $_SESSION['code_daily'] ?? ['day' => $dayKey, 'count' => 0];
if (($daily['day'] ?? '') !== $dayKey) {
    $daily = ['day' => $dayKey, 'count' => 0];
}
if ((int)$daily['count'] >= $dailyLimit) {
    json_out(['ok' => false, 'message' => '今日验证码发送次数已达上限，请明天再试']);
}

$code = random_int(100000, 999999);
$html = registration_mail_html($code, $ttl);
$text = "你好：\n\n你正在注册 Paradigm Reboot 私服网站账号。\n"
    . "你的验证码是：{$code}\n"
    . "验证码 " . max(1, intdiv($ttl, 60)) . " 分钟内有效，请勿泄露给他人。\n\n"
    . "如果不是你本人操作，请忽略这封邮件。";
[$ok, $error] = resend_send($email, 'Paradigm Reboot Server - 注册验证码', $text, $html);
if (!$ok) {
    json_out(['ok' => false, 'message' => $error ?? '邮件发送失败']);
}

$_SESSION['verify_code'] = [
    'code'     => hash('sha256', (string)$code),
    'email'    => $email,
    'expires'  => $now + $ttl,
    'attempts' => 0,
];
$_SESSION['code_send_last'] = ['email' => $email, 'ts' => $now];
$daily['count'] = (int)$daily['count'] + 1;
$_SESSION['code_daily'] = $daily;

json_out(['ok' => true, 'message' => '验证码已发送至 ' . $email . '，请查收']);
