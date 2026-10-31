<?php
declare(strict_types=1);

/**
 * 登录页。
 */

require_once __DIR__ . '/includes/bootstrap.php';
require_once __DIR__ . '/includes/auth.php';
require_once __DIR__ . '/includes/turnstile.php';
require_once __DIR__ . '/includes/layout.php';

if (current_user() !== null) {
    redirect(url('index.php'));
}

$error = null;
$email = '';

if ($_SERVER['REQUEST_METHOD'] === 'POST') {
    if (!csrf_check()) {
        $error = '会话已过期，请刷新页面后重试';
    } else {
        [$tsOk, $tsError] = turnstile_verify($_POST['cf-turnstile-response'] ?? '');
        $email = post_string('email');
        $password = (string)($_POST['password'] ?? '');

        if (!$tsOk) {
            $error = $tsError;
        } elseif ($email === '' || $password === '') {
            $error = '请输入邮箱和密码';
        } else {
            [$ok, $message] = user_login($email, $password);
            if ($ok) {
                redirect(url('index.php'));
            }
            $error = $message;
        }
    }
}

auth_page_start([
    'title'    => '登录',
    'heading'  => '欢迎回来',
    'subtitle' => '使用游戏账号的邮箱与密码登录。',
    'kicker'   => 'PARADIGM · LOGIN',
]);
?>

<?php if ($error !== null): ?>
    <div class="alert alert-error"><?= e($error) ?></div>
<?php endif; ?>

<form method="post" action="<?= e(url('login.php')) ?>" class="form" novalidate>
    <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">

    <div class="field">
        <label for="email">邮箱</label>
        <input type="email" id="email" name="email" value="<?= e($email) ?>" required autofocus
               autocomplete="email" placeholder="注册时使用的邮箱" maxlength="255">
    </div>

    <div class="field">
        <label for="password">密码</label>
        <input type="password" id="password" name="password" required
               autocomplete="current-password" placeholder="输入密码">
    </div>

    <?php render_turnstile_widget(); ?>

    <button type="submit" class="btn btn-primary btn-block">登 录</button>
</form>

<div class="auth-foot">
    <a href="<?= e(url('forgot-password.php')) ?>">忘记密码？</a>
</div>

<div class="auth-foot">
    <span>还没有账号？</span>
    <a href="<?= e(url('register.php')) ?>">立即注册</a>
</div>

<div class="auth-note">
    <?= nav_icon('clock') ?>
    <span>游戏内注册已关闭，账号请在网站创建。</span>
</div>

<?php auth_page_end(); ?>
