<?php
declare(strict_types=1);

/**
 * 忘记密码：发送重置链接。
 */

require_once __DIR__ . '/includes/bootstrap.php';
require_once __DIR__ . '/includes/auth.php';
require_once __DIR__ . '/includes/password_reset.php';
require_once __DIR__ . '/includes/turnstile.php';
require_once __DIR__ . '/includes/layout.php';

if (current_user() !== null) {
    redirect(url('index.php'));
}

$error = null;
$success = null;
$email = '';

if ($_SERVER['REQUEST_METHOD'] === 'POST') {
    $email = post_string('email');
    $emailLen = function_exists('mb_strlen') ? mb_strlen($email) : strlen($email);

    if (!csrf_check()) {
        $error = '会话已过期，请刷新页面后重试';
    } elseif ($emailLen < 4 || $emailLen > 255 || !str_contains($email, '@') || !str_contains($email, '.')) {
        $error = '邮箱格式不正确';
    } else {
        [$tsOk, $tsError] = turnstile_verify($_POST['cf-turnstile-response'] ?? '');
        if (!$tsOk) {
            $error = $tsError;
        } else {
            $config = app_config();
            $cooldown = max(10, (int)($config['password_reset_resend_cooldown'] ?? 60));
            $now = time();
            app_session_start();
            $last = $_SESSION['reset_send_last'] ?? null;

            if (is_array($last)
                && (string)($last['email'] ?? '') === $email
                && (int)($last['ts'] ?? 0) + $cooldown > $now) {
                $wait = (int)$last['ts'] + $cooldown - $now;
                $error = '发送过于频繁，请 ' . $wait . ' 秒后再试';
            } else {
                [$ok, $message] = password_reset_request($email);
                if ($ok) {
                    $_SESSION['reset_send_last'] = ['email' => $email, 'ts' => $now];
                    $success = $message;
                } else {
                    $error = $message;
                }
            }
        }
    }
}

auth_page_start([
    'title'    => '找回密码',
    'heading'  => '找回密码',
    'subtitle' => '输入注册邮箱，我们会发送一封带有重置链接的邮件。',
    'kicker'   => 'PARADIGM · RESET',
]);
?>

<?php if ($error !== null): ?>
    <div class="alert alert-error"><?= e($error) ?></div>
<?php endif; ?>

<?php if ($success !== null): ?>
    <div class="alert alert-success"><?= e($success) ?></div>
<?php endif; ?>

<form method="post" action="<?= e(url('forgot-password.php')) ?>" class="form" novalidate>
    <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">

    <div class="field">
        <label for="email">注册邮箱</label>
        <input type="email" id="email" name="email" value="<?= e($email) ?>" required
               autocomplete="email" placeholder="name@example.com" maxlength="255">
        <p class="hint">重置链接默认 30 分钟内有效，只能使用一次。</p>
    </div>

    <?php render_turnstile_widget(); ?>

    <button type="submit" class="btn btn-primary btn-block">发送重置邮件</button>
</form>

<div class="auth-foot">
    <span>想起密码了？</span>
    <a href="<?= e(url('login.php')) ?>">返回登录</a>
</div>

<div class="auth-note">
    <?= nav_icon('key') ?>
    <span>被封禁的账号不会收到重置邮件；如果长时间没有收到，请检查垃圾箱。</span>
</div>

<?php auth_page_end(); ?>
