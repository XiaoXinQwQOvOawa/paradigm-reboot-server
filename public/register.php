<?php
declare(strict_types=1);

/**
 * 注册页：邮箱验证码 + 邀请码 + 邮箱密码。
 */

require_once __DIR__ . '/includes/bootstrap.php';
require_once __DIR__ . '/includes/auth.php';
require_once __DIR__ . '/includes/invite.php';
require_once __DIR__ . '/includes/turnstile.php';
require_once __DIR__ . '/includes/layout.php';

if (current_user() !== null) {
    redirect(url('index.php'));
}

$config = app_config();
$error = null;
$email = '';
$inviteCode = query_string('invite');
$inviteRequired = !empty($config['invite_required']);

if ($_SERVER['REQUEST_METHOD'] === 'POST') {
    $email = post_string('email');
    $code = post_string('code');
    $inviteCode = strtoupper(post_string('invite_code'));
    $password = (string)($_POST['password'] ?? '');
    $password2 = (string)($_POST['password2'] ?? '');

    if (!csrf_check()) {
        $error = '会话已过期，请刷新页面后重试';
    } else {
        [$tsOk, $tsError] = turnstile_verify($_POST['cf-turnstile-response'] ?? '');
        if (!$tsOk) {
            $error = $tsError;
        } else {
            $invalid = validate_register_input($email, $password, $password2);
            if ($invalid !== null) {
                $error = $invalid;
            } elseif (user_find_by_email($email) !== null) {
                $error = '该邮箱已被注册，请直接登录';
            } elseif ($inviteRequired && $inviteCode === '') {
                $error = '请输入邀请码';
            } else {
                app_session_start();
                $vc = $_SESSION['verify_code'] ?? null;
                if (!is_array($vc)
                    || empty($vc['code'])
                    || empty($vc['email'])
                    || empty($vc['expires'])
                    || !isset($vc['attempts'])) {
                    $error = '请先获取邮箱验证码';
                } elseif (strcasecmp((string)$vc['email'], $email) !== 0) {
                    $error = '验证码与邮箱不匹配，请重新获取';
                } elseif ((int)$vc['expires'] < time()) {
                    $error = '验证码已过期，请重新获取';
                    unset($_SESSION['verify_code']);
                } elseif ((int)$vc['attempts'] >= 5) {
                    $error = '验证码错误次数过多，请重新获取';
                    unset($_SESSION['verify_code']);
                } elseif (!hash_equals((string)$vc['code'], hash('sha256', $code))) {
                    $_SESSION['verify_code']['attempts'] = (int)$vc['attempts'] + 1;
                    $error = '验证码错误';
                } elseif ($inviteRequired && !invite_find_available($inviteCode)) {
                    $error = '邀请码不存在或已被使用';
                } else {
                    [$ok, $message, $userId] = user_create($email, $password);
                    if (!$ok || $userId === null) {
                        $error = $message ?? '注册失败，请稍后重试';
                    } else {
                        if ($inviteRequired) {
                            [$claimed, $claimError] = invite_claim($inviteCode, $userId);
                            if (!$claimed) {
                                user_delete($userId);
                                $error = $claimError ?? '邀请码已被占用';
                            }
                        }
                        if ($error === null) {
                            unset($_SESSION['verify_code']);
                            $_SESSION['uid'] = $userId;
                            session_regenerate_id(true);
                            flash_set('success', '注册成功，欢迎加入 Paradigm Reboot Server！');
                            redirect(url('index.php'));
                        }
                    }
                }
            }
        }
    }
    $inviteRequired = !empty($config['invite_required']);
}

auth_page_start([
    'title'    => '注册',
    'heading'  => '创建账号',
    'subtitle' => $inviteRequired
        ? '需要邮箱验证码与有效邀请码，完成后即可进入用户中心。'
        : '通过邮箱验证码创建账号，完成后即可进入用户中心。',
    'kicker'   => 'PARADIGM · REGISTER',
]);
?>

<?php if ($error !== null): ?>
    <div class="alert alert-error"><?= e($error) ?></div>
<?php endif; ?>

<form method="post" action="<?= e(url('register.php')) ?>" class="form" novalidate>
    <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">

    <div class="field">
        <label for="email">邮箱</label>
        <div class="field-row">
            <input type="email" id="email" name="email" value="<?= e($email) ?>" required
                   autocomplete="email" placeholder="name@example.com" maxlength="255">
            <button type="button" id="send-code-btn" class="btn btn-ghost"
                    data-endpoint="<?= e(url('api/send_code.php')) ?>">发送验证码</button>
        </div>
        <p class="hint">验证码通过 Resend 发送，10 分钟内有效</p>
    </div>

    <div class="field">
        <label for="code">邮箱验证码</label>
        <input type="text" id="code" name="code" required inputmode="numeric"
               pattern="[0-9]{6}" placeholder="6 位数字验证码" maxlength="6" autocomplete="one-time-code">
    </div>

    <?php if ($inviteRequired): ?>
    <div class="field">
        <label for="invite_code">邀请码</label>
        <div class="field-row">
            <input type="text" id="invite_code" name="invite_code" value="<?= e($inviteCode) ?>" required
                   autocomplete="off" placeholder="请输入邀请码" maxlength="32">
            <a class="btn btn-ghost" href="https://shop.xiaoxinww.xin/cat/3"
               target="_blank" rel="noopener noreferrer">获取邀请码</a>
        </div>
        <p class="hint">需要有效的网站邀请码才能注册</p>
    </div>
    <?php endif; ?>

    <div class="field-row">
        <div class="field">
            <label for="password">密码</label>
            <input type="password" id="password" name="password" required
                   autocomplete="new-password" placeholder="8-32 个字符" minlength="8" maxlength="32">
        </div>
        <div class="field">
            <label for="password2">确认密码</label>
            <input type="password" id="password2" name="password2" required
                   autocomplete="new-password" placeholder="再次输入密码" minlength="8" maxlength="32">
        </div>
    </div>

    <?php render_turnstile_widget(); ?>

    <button type="submit" class="btn btn-primary btn-block">注 册</button>
</form>

<div class="auth-foot">
    <span>已有账号？</span>
    <a href="<?= e(url('login.php')) ?>">返回登录</a>
</div>

<div class="auth-note">
    <?= nav_icon('spark') ?>
    <span>注册后首次进入游戏时，可以继续在游戏内或网站设置用户名。</span>
</div>

<?php auth_page_end(); ?>
