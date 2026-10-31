<?php
declare(strict_types=1);

/**
 * 会话、登录、注册与管理员判定。
 */

require_once __DIR__ . '/bootstrap.php';

/* ============================ 当前用户 ============================ */

function current_user(): ?array
{
    static $resolved = false;
    static $cached = null;
    if ($resolved) {
        return $cached;
    }
    $resolved = true;

    app_session_start();

    $uid = $_SESSION['uid'] ?? null;
    if (!is_string($uid) || !preg_match('/^[a-f0-9]{24}$/', $uid)) {
        return $cached = null;
    }

    $user = user_find_by_id($uid);
    if ($user === null) {
        $_SESSION = [];
        session_regenerate_id(true);
        return $cached = null;
    }

    $ban = user_ban_message($uid);
    if ($ban !== null) {
        $_SESSION = [];
        session_regenerate_id(true);
        flash_set('error', $ban);
        return $cached = null;
    }

    $user['qq'] = user_qq($uid);
    $user['is_admin'] = user_is_admin($user);
    $user['is_banned'] = false;
    return $cached = $user;
}

function require_login(): array
{
    $user = current_user();
    if ($user === null) {
        redirect(url('login.php'));
    }
    return $user;
}

function is_current_admin(): bool
{
    $user = current_user();
    return $user !== null && !empty($user['is_admin']);
}

function require_admin(): array
{
    $user = current_user();
    if ($user === null) {
        redirect(url('login.php'));
    }
    if (empty($user['is_admin'])) {
        flash_set('error', '你没有访问管理后台的权限');
        redirect(url('index.php'));
    }
    return $user;
}

/* ============================ 登录 ============================ */

/**
 * @return array{0: bool, 1: ?string}
 */
function user_login(string $email, string $password): array
{
    $user = user_find_by_email($email);
    if ($user === null) {
        return [false, '邮箱或密码错误'];
    }

    $ban = user_ban_message((string)$user['id']);
    if ($ban !== null) {
        return [false, $ban];
    }

    if (!user_check_password($user, $password)) {
        return [false, '邮箱或密码错误'];
    }

    app_session_start();
    $_SESSION['uid'] = (string)$user['id'];
    session_regenerate_id(true);
    return [true, null];
}

function user_logout(): void
{
    app_session_start();
    $_SESSION = [];
    if (ini_get('session.use_cookies')) {
        $params = session_get_cookie_params();
        setcookie(session_name(), '', time() - 42000, $params['path'], $params['domain'], (bool)$params['secure'], (bool)$params['httponly']);
    }
    session_destroy();
}

/* ============================ 注册 ============================ */

function validate_register_input(string $email, string $password, string $password2): ?string
{
    $emailLen = function_exists('mb_strlen') ? mb_strlen($email) : strlen($email);
    if ($emailLen < 4 || $emailLen > 255 || !str_contains($email, '@') || !str_contains($email, '.')) {
        return '邮箱格式不正确';
    }
    if (strlen($password) < 8 || strlen($password) > 32) {
        return '密码长度需为 8-32 个字符';
    }
    if ($password !== $password2) {
        return '两次输入的密码不一致';
    }
    return null;
}

/**
 * @return array{0: bool, 1: ?string, 2?: ?string}
 */
function user_register(string $email, string $password): array
{
    $invalid = validate_register_input($email, $password, $password);
    if ($invalid !== null) {
        return [false, $invalid, null];
    }
    return user_create($email, $password);
}
