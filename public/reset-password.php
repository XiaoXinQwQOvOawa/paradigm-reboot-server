<?php
declare(strict_types=1);

/**
 * 重置密码：校验一次性 token 并设置新密码。
 */

require_once __DIR__ . '/includes/bootstrap.php';
require_once __DIR__ . '/includes/auth.php';
require_once __DIR__ . '/includes/password_reset.php';
require_once __DIR__ . '/includes/turnstile.php';
require_once __DIR__ . '/includes/layout.php';

$token = post_string('token', query_string('token'));
$reset = password_reset_find($token);
$error = null;
$banned = false;

if ($reset !== null && user_ban_message((string)$reset['user_id']) !== null) {
    $banned = true;
    $error = '该账号已被封禁，无法重置密码';
}

if ($_SERVER['REQUEST_METHOD'] === 'POST' && $reset !== null && !$banned) {
    $password = (string)($_POST['password'] ?? '');
    $password2 = (string)($_POST['password2'] ?? '');

    if (!csrf_check()) {
        $error = '会话已过期，请刷新页面后重试';
    } else {
        [$tsOk, $tsError] = turnstile_verify($_POST['cf-turnstile-response'] ?? '');
        if (!$tsOk) {
            $error = $tsError;
        } elseif ($password !== $password2) {
            $error = '两次输入的密码不一致';
        } else {
            [$ok, $result] = password_reset_complete($token, $password);
            if ($ok) {
                app_session_start();
                $_SESSION = [];
                session_regenerate_id(true);
                flash_set('success', '密码已重置，请使用新密码登录');
                redirect(url('login.php'));
            }
            $error = (string)$result;
        }
    }
}

auth_page_start([
    'title'    => '重置密码',
    'heading'  => '设置新密码',
    'subtitle' => $reset !== null
        ? '为账号 ' . ((string)($reset['username'] ?? '') !== '' ? (string)$reset['username'] : (string)$reset['email']) . ' 设置一个新的登录密码。'
        : '这个重置链接无效或已经过期。',
    'kicker'   => 'PARADIGM · RESET',
]);
?>

<?php if ($error !== null): ?>
    <div class="alert alert-error"><?= e($error) ?></div>
<?php endif; ?>

<?php if ($reset === null): ?>
    <div class="auth-foot">
        <a href="<?= e(url('forgot-password.php')) ?>">重新申请重置邮件</a>
    </div>
<?php elseif ($banned): ?>
    <div class="auth-foot">
        <a href="<?= e(url('login.php')) ?>">返回登录</a>
    </div>
<?php else: ?>
    <form method="post" action="<?= e(url('reset-password.php')) ?>" class="form" novalidate>
        <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
        <input type="hidden" name="token" value="<?= e($token) ?>">

        <div class="field">
            <label for="password">新密码（8-32 个字符）</label>
            <input type="password" id="password" name="password" required
                   autocomplete="new-password" placeholder="请输入新密码" minlength="8" maxlength="32">
        </div>

        <div class="field">
            <label for="password2">确认新密码</label>
            <input type="password" id="password2" name="password2" required
                   autocomplete="new-password" placeholder="再次输入新密码" minlength="8" maxlength="32">
        </div>

        <?php render_turnstile_widget(); ?>

        <button type="submit" class="btn btn-primary btn-block">重置密码</button>
    </form>

    <div class="auth-foot">
        <span>想起来了？</span>
        <a href="<?= e(url('login.php')) ?>">返回登录</a>
    </div>

    <div class="auth-note">
        <?= nav_icon('key') ?>
        <span>重置成功后，网站已有的登录状态会失效。</span>
    </div>
<?php endif; ?>

<?php auth_page_end(); ?>
