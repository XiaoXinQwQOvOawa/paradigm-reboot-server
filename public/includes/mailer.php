<?php
declare(strict_types=1);

/**
 * Resend.com 邮件发送（文本 + 可选 HTML）。
 */

require_once __DIR__ . '/bootstrap.php';

function resend_config(): array
{
    $config = app_config();
    return is_array($config['resend'] ?? null) ? $config['resend'] : [];
}

function normalize_from(string $from): ?string
{
    $from = trim((string)preg_replace('/[\r\n\t]+/', ' ', $from));
    $from = (string)preg_replace('/\s+/', ' ', $from);
    if ($from === '') {
        return null;
    }
    if (preg_match('/^[^\s<>@]+@[^\s<>@]+\.[^\s<>@]+$/', $from)) {
        return $from;
    }
    if (preg_match('/^(.+?)\s*<([^\s<>@]+@[^\s<>@]+\.[^\s<>@]+)>$/u', $from, $match)) {
        return trim($match[1]) . ' <' . $match[2] . '>';
    }
    return null;
}

/**
 * @return array{0: bool, 1: ?string}
 */
function resend_send(string $to, string $subject, string $text, ?string $html = null): array
{
    $conf = resend_config();
    if (empty($conf['enabled'])) {
        return [false, 'Resend 未启用：请在 public/config.php 中设置 resend.enabled = true'];
    }
    if (trim((string)($conf['api_key'] ?? '')) === '') {
        return [false, 'Resend 未配置：请填写 public/config.php 中的 resend.api_key'];
    }

    $from = normalize_from((string)($conf['from'] ?? ''));
    if ($from === null) {
        return [false, '发件地址格式不正确，请使用 `Name <email@example.com>` 或 `email@example.com`'];
    }

    $payload = [
        'from' => $from,
        'to' => [$to],
        'subject' => $subject,
        'text' => $text,
    ];
    if ($html !== null && $html !== '') {
        $payload['html'] = $html;
    }

    $ch = curl_init((string)($conf['api_url'] ?? 'https://api.resend.com/emails'));
    curl_setopt_array($ch, [
        CURLOPT_POST => true,
        CURLOPT_POSTFIELDS => json_encode($payload, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES),
        CURLOPT_RETURNTRANSFER => true,
        CURLOPT_TIMEOUT => 20,
        CURLOPT_CONNECTTIMEOUT => 10,
        CURLOPT_HTTPHEADER => [
            'Authorization: Bearer ' . (string)$conf['api_key'],
            'Content-Type: application/json',
        ],
    ]);

    $body = curl_exec($ch);
    $errno = curl_errno($ch);
    $error = curl_error($ch);
    $status = (int)curl_getinfo($ch, CURLINFO_RESPONSE_CODE);
    curl_close($ch);

    if ($errno !== 0) {
        return [false, '邮件发送失败（网络错误）：' . $error];
    }
    if ($status < 200 || $status >= 300) {
        $message = 'HTTP ' . $status;
        $response = json_decode((string)$body, true);
        if (is_array($response) && !empty($response['message'])) {
            $message .= '：' . $response['message'];
        }
        return [false, '邮件发送失败：' . $message];
    }
    return [true, null];
}

function registration_mail_html(int $code, int $ttlSeconds): string
{
    $minutes = max(1, intdiv($ttlSeconds, 60));
    return '<div style="margin:0;padding:36px 16px;background:#050a12;font-family:\'Segoe UI\',\'PingFang SC\',\'Microsoft YaHei\',sans-serif;">'
        . '<div style="max-width:520px;margin:0 auto;border:1px solid rgba(90,200,250,.22);border-radius:20px;'
        . 'background:linear-gradient(160deg,#0d1a2b,#071019);padding:34px 30px;color:#edf6ff;">'
        . '<div style="font-size:12px;letter-spacing:4px;color:#5ac8fa;text-transform:uppercase;">Paradigm Reboot Server</div>'
        . '<div style="font-size:24px;font-weight:700;margin-top:10px;color:#f4fbff;">邮箱验证</div>'
        . '<p style="margin:18px 0 22px;font-size:14px;line-height:1.8;color:#b7d2e6;">'
        . '感谢注册本服务器。请在注册页面输入下面的验证码，完成邮箱验证：</p>'
        . '<div style="padding:18px 0;border:1px dashed rgba(90,200,250,.5);border-radius:14px;'
        . 'background:rgba(90,200,250,.08);text-align:center;font-size:38px;font-weight:700;'
        . 'letter-spacing:10px;color:#bceeff;">' . $code . '</div>'
        . '<p style="margin:22px 0 0;font-size:13px;line-height:1.8;color:#8aa9c0;">'
        . '验证码 ' . $minutes . ' 分钟内有效，请勿泄露给他人。如果不是你本人操作，请忽略这封邮件。</p>'
        . '<p style="margin:18px 0 0;font-size:12px;color:#5f7890;">PARADIGM · RE:BOOT</p>'
        . '</div></div>';
}

function password_reset_mail_html(string $name, string $link, int $ttlSeconds): string
{
    $minutes = max(1, intdiv($ttlSeconds, 60));
    $safeName = e($name !== '' ? $name : '玩家');
    $safeLink = e($link);
    return '<div style="margin:0;padding:36px 16px;background:#050a12;font-family:\'Segoe UI\',\'PingFang SC\',\'Microsoft YaHei\',sans-serif;">'
        . '<div style="max-width:520px;margin:0 auto;border:1px solid rgba(90,200,250,.22);border-radius:20px;'
        . 'background:linear-gradient(160deg,#0d1a2b,#071019);padding:34px 30px;color:#edf6ff;">'
        . '<div style="font-size:12px;letter-spacing:4px;color:#5ac8fa;text-transform:uppercase;">Paradigm Reboot Server</div>'
        . '<div style="font-size:24px;font-weight:700;margin-top:10px;color:#f4fbff;">密码重置</div>'
        . '<p style="margin:18px 0 22px;font-size:14px;line-height:1.8;color:#b7d2e6;">'
        . $safeName . '，我们收到了重置你的网站登录密码的请求。点击下面的按钮设置新密码：</p>'
        . '<p style="margin:0 0 22px;text-align:center;">'
        . '<a href="' . $safeLink . '" style="display:inline-block;padding:13px 30px;border-radius:12px;'
        . 'background:linear-gradient(160deg,#5ac8fa,#2a8fc4);color:#04121c;font-size:14px;font-weight:700;'
        . 'text-decoration:none;">重置密码</a></p>'
        . '<p style="margin:0 0 18px;font-size:12px;line-height:1.8;color:#8aa9c0;word-break:break-all;">'
        . '如果按钮无法点击，请复制以下链接到浏览器打开：<br>'
        . '<a href="' . $safeLink . '" style="color:#9fe4ff;">' . $safeLink . '</a></p>'
        . '<p style="margin:0;font-size:13px;line-height:1.8;color:#8aa9c0;">'
        . '链接 ' . $minutes . ' 分钟内有效，只能使用一次。如果不是你本人操作，请忽略这封邮件。</p>'
        . '<p style="margin:18px 0 0;font-size:12px;color:#5f7890;">PARADIGM · RE:BOOT</p>'
        . '</div></div>';
}
