<?php
declare(strict_types=1);

/**
 * 应用引导：配置、会话、CSRF、通用工具。
 */

define('PARADIGM_WEB', true);

function app_config(): array
{
    static $config = null;
    if ($config !== null) {
        return $config;
    }

    $file = dirname(__DIR__) . '/config.php';
    if (!is_file($file)) {
        http_response_code(500);
        exit('缺少 public/config.php，请复制 config.example.php 并填写数据库配置。');
    }

    $config = require $file;
    if (!is_array($config)) {
        http_response_code(500);
        exit('public/config.php 必须返回数组。');
    }
    return $config;
}

$config = app_config();

if (!empty($config['timezone']) && is_string($config['timezone'])) {
    date_default_timezone_set($config['timezone']);
}

if (!headers_sent()) {
    header('X-Content-Type-Options: nosniff');
    header('X-Frame-Options: SAMEORIGIN');
    header('Referrer-Policy: same-origin');
    header('Cache-Control: private, no-store, no-cache, must-revalidate, max-age=0');
}

require_once __DIR__ . '/db.php';
require_once __DIR__ . '/game.php';

/* ============================ 会话 ============================ */

/** 探测 Redis 是否真的可用（扩展存在、能连上、能 PING） */
function app_redis_session_ready(array $redis): bool
{
    if (!class_exists('Redis')) {
        return false;
    }

    $host = trim((string)($redis['host'] ?? ''));
    $port = (int)($redis['port'] ?? 6379);
    $timeout = max(0.1, (float)($redis['timeout'] ?? 1.0));
    if ($host === '' || $port <= 0) {
        return false;
    }

    try {
        $client = new Redis();
        if (!$client->connect($host, $port, $timeout)) {
            return false;
        }
        $password = (string)($redis['password'] ?? '');
        if ($password !== '' && !$client->auth($password)) {
            return false;
        }
        $database = max(0, (int)($redis['database'] ?? 0));
        if ($database > 0) {
            $client->select($database);
        }
        $pong = $client->ping();
        $client->close();
        return $pong === true || $pong === '+PONG' || $pong === 'PONG';
    } catch (Throwable $e) {
        return false;
    }
}

/** 组装 phpredis 会话处理器所需的 save_path */
function app_redis_session_save_path(array $redis): string
{
    $host = trim((string)($redis['host'] ?? '127.0.0.1'));
    $port = (int)($redis['port'] ?? 6379);
    $timeout = number_format(max(0.1, (float)($redis['timeout'] ?? 1.0)), 2, '.', '');
    $timeout = rtrim(rtrim($timeout, '0'), '.');

    $params = [];
    $password = (string)($redis['password'] ?? '');
    if ($password !== '') {
        $params[] = 'auth=' . rawurlencode($password);
    }
    $params[] = 'database=' . max(0, (int)($redis['database'] ?? 0));
    $params[] = 'timeout=' . $timeout;

    $prefix = (string)($redis['prefix'] ?? '');
    if ($prefix !== '') {
        $params[] = 'prefix=' . rawurlencode($prefix);
    }

    return 'tcp://' . $host . ':' . $port . '?' . implode('&', $params);
}

function app_session_start(): void
{
    if (session_status() === PHP_SESSION_ACTIVE) {
        return;
    }

    $config = app_config();
    $lifetime = max(3600, (int)($config['session_lifetime'] ?? 60 * 60 * 24 * 30));

    @ini_set('session.gc_maxlifetime', (string)$lifetime);
    @ini_set('session.cookie_lifetime', (string)$lifetime);
    @ini_set('session.use_strict_mode', '1');

    $redis = isset($config['session_redis']) && is_array($config['session_redis'])
        ? $config['session_redis']
        : [];
    $handler = strtolower(trim((string)($config['session_handler'] ?? 'files')));
    if ($handler !== 'redis' || !app_redis_session_ready($redis)) {
        $handler = 'files';
    }

    if ($handler === 'redis') {
        @ini_set('session.save_handler', 'redis');
        @ini_set('session.save_path', app_redis_session_save_path($redis));
    } else {
        @ini_set('session.save_handler', 'files');

        $savePath = trim((string)($config['session_save_path'] ?? ''));
        if ($savePath === '') {
            $savePath = rtrim(sys_get_temp_dir(), '/\\') . DIRECTORY_SEPARATOR . 'paradigm_web_sessions';
        }
        if (!is_dir($savePath)) {
            @mkdir($savePath, 0770, true);
        }
        if (is_dir($savePath) && is_writable($savePath)) {
            @ini_set('session.save_path', $savePath);
        } else {
            @ini_set('session.save_path', rtrim(sys_get_temp_dir(), '/\\'));
        }
    }

    $secure = (!empty($_SERVER['HTTPS']) && $_SERVER['HTTPS'] !== 'off')
        || (int)($_SERVER['SERVER_PORT'] ?? 0) === 443;
    $forwardedProto = strtolower(trim(explode(',', (string)($_SERVER['HTTP_X_FORWARDED_PROTO'] ?? ''))[0]));
    if ($forwardedProto === 'https') {
        $secure = true;
    }

    session_name((string)($config['session_name'] ?? 'paradigm_web'));
    session_set_cookie_params([
        'lifetime' => $lifetime,
        'path'     => '/',
        'domain'   => '',
        'secure'   => $secure,
        'httponly' => true,
        'samesite' => 'Lax',
    ]);

    if (@session_start() === false) {
        error_log('[paradigm-web] session_start() 失败，会话相关功能可能不可用');
    }
}

/* ============================ 通用工具 ============================ */

function e(mixed $value): string
{
    return htmlspecialchars((string)$value, ENT_QUOTES, 'UTF-8');
}

function redirect(string $url): never
{
    header('Location: ' . $url);
    exit;
}

function app_base(): string
{
    static $base = null;
    if ($base !== null) {
        return $base;
    }

    $root = realpath(dirname(__DIR__));
    $script = isset($_SERVER['SCRIPT_FILENAME']) ? realpath($_SERVER['SCRIPT_FILENAME']) : false;
    if ($root === false || $script === false) {
        return $base = '';
    }

    $root = str_replace('\\', '/', $root);
    $dir = str_replace('\\', '/', dirname($script));
    if ($dir === $root) {
        return $base = '';
    }
    if (str_starts_with($dir . '/', rtrim($root, '/') . '/')) {
        $relative = trim(substr($dir, strlen($root)), '/');
        if ($relative === '') {
            return $base = '';
        }
        return $base = str_repeat('../', count(explode('/', $relative)));
    }
    return $base = '';
}

function url(string $path = ''): string
{
    $path = ltrim($path, '/');
    $base = app_base();
    if ($path === '') {
        return $base === '' ? './' : $base;
    }
    return $base . $path;
}

function app_absolute_url(string $path = ''): string
{
    $path = ltrim($path, '/');
    $config = app_config();
    $base = trim((string)($config['site_url'] ?? ''));
    if ($base !== '') {
        return rtrim($base, '/') . ($path !== '' ? '/' . $path : '/');
    }

    $https = (!empty($_SERVER['HTTPS']) && $_SERVER['HTTPS'] !== 'off')
        || (int)($_SERVER['SERVER_PORT'] ?? 0) === 443;
    $forwardedProto = strtolower(trim(explode(',', (string)($_SERVER['HTTP_X_FORWARDED_PROTO'] ?? ''))[0]));
    if ($forwardedProto === 'https') {
        $https = true;
    }

    $host = trim(explode(',', (string)($_SERVER['HTTP_X_FORWARDED_HOST'] ?? $_SERVER['HTTP_HOST'] ?? 'localhost'))[0]);
    $host = (string)preg_replace('/[^A-Za-z0-9\.\-:\[\]]/', '', $host);
    if ($host === '') {
        $host = 'localhost';
    }

    $script = str_replace('\\', '/', (string)($_SERVER['SCRIPT_NAME'] ?? '/index.php'));
    $dir = rtrim(dirname($script), '/');
    if ($dir === '.' || $dir === '\\') {
        $dir = '';
    }

    return ($https ? 'https' : 'http') . '://' . $host . $dir . '/' . $path;
}

function asset_url(string $path): string
{
    $path = ltrim($path, '/');
    $file = dirname(__DIR__) . '/' . $path;
    $version = is_file($file) ? (string)filemtime($file) : '1';
    return url($path) . '?v=' . rawurlencode($version);
}

/* ---------- 一次性提示 ---------- */

function flash_set(string $type, string $message): void
{
    app_session_start();
    if (!isset($_SESSION['flash'])) {
        $_SESSION['flash'] = [];
    }
    $_SESSION['flash'][] = ['type' => $type, 'msg' => $message];
}

function flash_get(): array
{
    app_session_start();
    $flash = $_SESSION['flash'] ?? [];
    unset($_SESSION['flash']);
    return $flash;
}

function render_flashes(): void
{
    foreach (flash_get() as $item) {
        $type = ($item['type'] ?? '') === 'success' ? 'success' : 'error';
        echo '<div class="alert alert-' . $type . '">' . e($item['msg'] ?? '') . '</div>';
    }
}

/* ---------- CSRF ---------- */

function csrf_token(): string
{
    app_session_start();
    if (empty($_SESSION['csrf'])) {
        $_SESSION['csrf'] = bin2hex(random_bytes(16));
    }
    return $_SESSION['csrf'];
}

function csrf_check(): bool
{
    app_session_start();
    $sent = (string)($_POST['_csrf'] ?? $_POST['csrf'] ?? '');
    return isset($_SESSION['csrf']) && $sent !== '' && hash_equals($_SESSION['csrf'], $sent);
}

/* ---------- 格式化 ---------- */

function format_duration(int $seconds): string
{
    $seconds = max(0, $seconds);
    $days = intdiv($seconds, 86400);
    $hours = intdiv($seconds % 86400, 3600);
    $minutes = intdiv($seconds % 3600, 60);

    $parts = [];
    if ($days > 0) {
        $parts[] = $days . ' 天';
    }
    if ($hours > 0) {
        $parts[] = $hours . ' 小时';
    }
    if ($minutes > 0 || $parts === []) {
        $parts[] = max(1, $minutes) . ' 分';
    }
    return implode(' ', $parts);
}

function first_char(string $value): string
{
    $value = trim($value);
    if ($value === '') {
        return '?';
    }
    if (function_exists('mb_substr')) {
        return mb_substr($value, 0, 1, 'UTF-8');
    }
    if (preg_match('/./us', $value, $match)) {
        return $match[0];
    }
    return $value[0];
}

function format_dt(mixed $value, string $fallback = '—'): string
{
    $time = db_time_to_ts($value);
    return $time === false ? $fallback : date('Y-m-d H:i', $time);
}

function format_date_value(mixed $value, string $fallback = '—'): string
{
    $time = db_time_to_ts($value);
    return $time === false ? $fallback : date('Y-m-d', $time);
}

/** MySQL DATETIME(3) 字符串（可能带 .123 毫秒）→ Unix 时间戳 */
function db_time_to_ts(mixed $value): int|false
{
    if ($value === null || $value === '') {
        return false;
    }
    if (is_numeric($value)) {
        $time = (int)$value;
        return $time > 0 ? $time : false;
    }
    $text = preg_replace('/\.\d+$/', '', trim((string)$value));
    $time = strtotime((string)$text);
    return $time !== false && $time > 0 ? $time : false;
}

function format_number(int|float $value): string
{
    return number_format((float)$value, 0, '.', ',');
}

function client_ip(): string
{
    $forwarded = trim(explode(',', (string)($_SERVER['HTTP_X_FORWARDED_FOR'] ?? ''))[0]);
    $ip = $forwarded !== '' ? $forwarded : (string)($_SERVER['REMOTE_ADDR'] ?? '');
    return substr($ip, 0, 64);
}

function post_string(string $key, string $default = ''): string
{
    $value = $_POST[$key] ?? $default;
    return is_string($value) ? trim($value) : $default;
}

function query_string(string $key, string $default = ''): string
{
    $value = $_GET[$key] ?? $default;
    return is_string($value) ? trim($value) : $default;
}

function json_out(array $payload, int $status = 200): never
{
    http_response_code($status);
    header('Content-Type: application/json; charset=utf-8');
    echo json_encode($payload, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
    exit;
}
