<?php
declare(strict_types=1);

/**
 * Cloudflare Turnstile 人机验证。
 * 未填写 site_key / secret_key 时自动视为关闭。
 */

require_once __DIR__ . '/bootstrap.php';

function turnstile_config(): array
{
    $config = app_config();
    return is_array($config['turnstile'] ?? null) ? $config['turnstile'] : [];
}

function turnstile_enabled(): bool
{
    $conf = turnstile_config();
    return !empty($conf['enabled'])
        && trim((string)($conf['site_key'] ?? '')) !== ''
        && trim((string)($conf['secret_key'] ?? '')) !== '';
}

function turnstile_site_key(): string
{
    return trim((string)(turnstile_config()['site_key'] ?? ''));
}

function render_turnstile_widget(): void
{
    if (!turnstile_enabled()) {
        return;
    }
    echo '<div class="turnstile-wrap"><div class="cf-turnstile" data-sitekey="' . e(turnstile_site_key())
        . '" data-theme="dark" data-language="zh-CN"></div></div>';
}

function render_turnstile_script(): void
{
    if (!turnstile_enabled()) {
        return;
    }
    echo '<script src="https://challenges.cloudflare.com/turnstile/v0/api.js" async defer></script>';
}

function render_turnstile_reset_after_post(): void
{
    if (!turnstile_enabled() || ($_SERVER['REQUEST_METHOD'] ?? 'GET') !== 'POST') {
        return;
    }
    echo '<script>(function(){var n=0;function r(){if(window.turnstile){window.turnstile.reset();}else if(n++<200){setTimeout(r,100);}}r();})();</script>';
}

/**
 * @return array{0: bool, 1: ?string}
 */
function turnstile_verify(?string $token): array
{
    if (!turnstile_enabled()) {
        return [true, null];
    }

    $token = trim((string)$token);
    if ($token === '') {
        return [false, '请先完成人机验证'];
    }

    $conf = turnstile_config();
    $payload = [
        'secret' => (string)$conf['secret_key'],
        'response' => $token,
    ];
    $remoteIp = client_ip();
    if ($remoteIp !== '') {
        $payload['remoteip'] = $remoteIp;
    }

    $ch = curl_init((string)($conf['verify_url'] ?? 'https://challenges.cloudflare.com/turnstile/v0/siteverify'));
    curl_setopt_array($ch, [
        CURLOPT_POST => true,
        CURLOPT_POSTFIELDS => http_build_query($payload),
        CURLOPT_RETURNTRANSFER => true,
        CURLOPT_TIMEOUT => 10,
        CURLOPT_CONNECTTIMEOUT => 5,
        CURLOPT_HTTPHEADER => ['Content-Type: application/x-www-form-urlencoded'],
    ]);

    $body = curl_exec($ch);
    $errno = curl_errno($ch);
    $error = curl_error($ch);
    $status = (int)curl_getinfo($ch, CURLINFO_RESPONSE_CODE);
    curl_close($ch);

    if ($errno !== 0) {
        return [false, '人机验证服务暂时不可用，请稍后重试（' . $error . '）'];
    }
    if ($status < 200 || $status >= 300) {
        return [false, '人机验证服务暂时不可用（HTTP ' . $status . '）'];
    }

    $result = json_decode((string)$body, true);
    if (!is_array($result)) {
        return [false, '人机验证响应异常，请刷新页面后重试'];
    }
    if (!empty($result['success'])) {
        return [true, null];
    }

    $codes = is_array($result['error-codes'] ?? null) ? $result['error-codes'] : [];
    if (in_array('timeout-or-duplicate', $codes, true)) {
        return [false, '人机验证已过期或重复使用，请刷新页面后重试'];
    }
    if (in_array('invalid-input-response', $codes, true)) {
        return [false, '人机验证失败，请重新验证'];
    }
    return [false, '人机验证失败，请刷新页面后重试'];
}
