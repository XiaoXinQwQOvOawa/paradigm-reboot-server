<?php
declare(strict_types=1);

/**
 * 用户设置：用户名 / 网站密码 / QQ 头像。
 */

require_once __DIR__ . '/../includes/bootstrap.php';
require_once __DIR__ . '/../includes/auth.php';
require_once __DIR__ . '/../includes/layout.php';

$user = require_login();
$uid = (string)$user['id'];
$error = null;
$qqBound = user_qq_bound($uid);
$qqEffective = $qqBound !== '' ? $qqBound : qq_from_email((string)$user['email']);

if ($_SERVER['REQUEST_METHOD'] === 'POST') {
    $action = post_string('action');

    if (!csrf_check()) {
        $error = '会话已过期，请刷新页面后重试';
    } elseif ($action === 'name') {
        if (!empty($user['hasSetUsername'])) {
            $error = '游戏内用户名已经设置过，无法再次修改';
        } else {
            [$ok, $message] = user_set_username($uid, post_string('username'));
            if ($ok) {
                flash_set('success', $message);
                redirect(url('pages/settings.php'));
            }
            $error = $message;
        }
    } elseif ($action === 'password') {
        $current = (string)($_POST['current_password'] ?? '');
        $password = (string)($_POST['new_password'] ?? '');
        $confirm = (string)($_POST['confirm_password'] ?? '');
        if (strlen($password) < 8 || strlen($password) > 32) {
            $error = '新密码长度需为 8-32 个字符';
        } elseif ($password !== $confirm) {
            $error = '两次输入的新密码不一致';
        } elseif (!user_check_password($user, $current)) {
            $error = '当前密码不正确';
        } else {
            try {
                user_set_password($uid, $password);
                flash_set('success', '网站密码已更新');
                redirect(url('pages/settings.php'));
            } catch (Throwable $exception) {
                $error = '密码更新失败，请稍后重试';
            }
        }
    } elseif ($action === 'economy') {
        $ac = filter_var(post_string('ac'), FILTER_VALIDATE_INT, ['options' => ['min_range' => 1, 'max_range' => 100000]]);
        $dp = filter_var(post_string('dp'), FILTER_VALIDATE_INT, ['options' => ['min_range' => 1, 'max_range' => 100000]]);
        $navi = filter_var(post_string('navi'), FILTER_VALIDATE_INT, ['options' => ['min_range' => 1, 'max_range' => 1000000]]);
        if ($ac === false || $dp === false || $navi === false) {
            $error = 'AC / DP 需为 1-100000 的整数，NAVI 需为 1-1000000 的整数';
        } else {
            try {
                user_set_economy($uid, (int)$ac, (int)$dp, (int)$navi);
                flash_set('success', 'AC / DP / NAVI 已更新，重新登录游戏后生效');
                redirect(url('pages/settings.php'));
            } catch (Throwable $exception) {
                $error = '货币保存失败，请稍后重试';
            }
        }
    } elseif ($action === 'qq') {
        $qq = isset($_POST['unbind']) ? '' : post_string('qq');
        if ($qq !== '' && !preg_match('/^[1-9][0-9]{4,11}$/', $qq)) {
            $error = 'QQ 号必须是 5-12 位数字，且不能以 0 开头';
        } else {
            try {
                user_set_qq($uid, $qq);
                flash_set('success', $qq === '' ? '已解绑 QQ 头像' : 'QQ 头像已保存');
                redirect(url('pages/settings.php'));
            } catch (Throwable $exception) {
                $error = '保存 QQ 号失败，请稍后重试';
            }
        }
    } else {
        $error = '未知操作';
    }

    $qqBound = user_qq_bound($uid);
    $qqEffective = $qqBound !== '' ? $qqBound : qq_from_email((string)$user['email']);
}

page_start([
    'title'    => '用户设置',
    'heading'  => '用户设置',
    'eyebrow'  => 'ACCOUNT · SETTINGS',
    'subtitle' => '修改用户名、AC / DP / NAVI、网站密码与 QQ 头像。',
    'active'   => 'settings',
]);
?>

<section class="page-hero">
    <div class="page-hero-main">
        <span class="eyebrow">ACCOUNT SETTINGS</span>
        <h2>调整你的账号设置</h2>
        <p>用户名、货币与密码会立即写入服务器数据库；QQ 头像只用于网站展示，游戏内不会读取。</p>
    </div>
    <div class="page-hero-side">
        <span class="big-number"><?= e(format_rating((int)$user['rating'])) ?></span>
        <span class="big-number-label">当前 Rating</span>
    </div>
    <span class="page-hero-mark" aria-hidden="true">PR</span>
</section>

<?php if ($error !== null): ?>
    <div class="alert alert-error"><?= e($error) ?></div>
<?php endif; ?>

<section class="card">
    <div class="card-head">
        <div><span class="eyebrow">ECONOMY</span><h3>AC / DP / NAVI</h3></div>
        <span class="pill mono">UID <?= e(user_uid_label($user)) ?></span>
    </div>
    <form method="post" action="<?= e(url('pages/settings.php')) ?>" class="form">
        <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
        <input type="hidden" name="action" value="economy">
        <div class="field-row">
            <div class="field">
                <label for="ac">AC（1-100000）</label>
                <input type="number" id="ac" name="ac" min="1" max="100000" step="1" value="<?= (int)$user['eco']['ac'] ?>" required>
            </div>
            <div class="field">
                <label for="dp">DP（1-100000）</label>
                <input type="number" id="dp" name="dp" min="1" max="100000" step="1" value="<?= (int)$user['eco']['dp'] ?>" required>
            </div>
            <div class="field">
                <label for="navi">NAVI（1-1000000）</label>
                <input type="number" id="navi" name="navi" min="1" max="1000000" step="1" value="<?= (int)$user['eco']['navi'] ?>" required>
            </div>
        </div>
        <div class="form-actions"><button type="submit" class="btn btn-primary">保存货币</button></div>
    </form>
    <p class="form-hint">直接写入服务器数据库，重新登录游戏后生效。AC / DP 上限 100000，NAVI 上限 1000000。</p>
</section>

<section class="card">
    <div class="card-head">
        <div><span class="eyebrow">USERNAME</span><h3>游戏内用户名</h3></div>
        <span class="card-head-meta">
            <span class="pill mono">UID <?= e(user_uid_label($user)) ?></span>
            <span class="pill"><?= e(user_display_name($user)) ?></span>
        </span>
    </div>
    <?php if (!empty($user['hasSetUsername'])): ?>
        <p class="form-hint">用户名已经设置过。为了与游戏内保持一致，网站不提供二次改名。</p>
    <?php else: ?>
        <form method="post" action="<?= e(url('pages/settings.php')) ?>" class="form">
            <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
            <input type="hidden" name="action" value="name">
            <div class="field">
                <label for="username">设置用户名（1-32 个字符）</label>
                <input type="text" id="username" name="username" required maxlength="32" placeholder="例如：Paradigm">
                <p class="hint">设置后会跳过游戏内的首次命名界面。</p>
            </div>
            <div class="form-actions"><button type="submit" class="btn btn-primary">保存用户名</button></div>
        </form>
    <?php endif; ?>
</section>

<section class="card">
    <div class="card-head">
        <div><span class="eyebrow">PASSWORD</span><h3>网站密码</h3></div>
        <?= nav_icon('key') ?>
    </div>
    <form method="post" action="<?= e(url('pages/settings.php')) ?>" class="form">
        <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
        <input type="hidden" name="action" value="password">
        <div class="field">
            <label for="current_password">当前密码</label>
            <input type="password" id="current_password" name="current_password" required autocomplete="current-password">
        </div>
        <div class="field-row">
            <div class="field">
                <label for="new_password">新密码（8-32 个字符）</label>
                <input type="password" id="new_password" name="new_password" required minlength="8" maxlength="32" autocomplete="new-password">
            </div>
            <div class="field">
                <label for="confirm_password">确认新密码</label>
                <input type="password" id="confirm_password" name="confirm_password" required minlength="8" maxlength="32" autocomplete="new-password">
            </div>
        </div>
        <div class="form-actions"><button type="submit" class="btn btn-primary">更新密码</button></div>
    </form>
    <p class="form-hint">修改后游戏客户端需要使用新密码重新登录；已签发的游戏 token 仍然有效，直到过期。</p>
</section>

<section class="card">
    <div class="card-head">
        <div><span class="eyebrow">QQ AVATAR</span><h3>QQ 头像</h3></div>
        <span class="pill <?= $qqEffective !== '' ? 'is-ok' : '' ?>">
            <?= $qqBound !== '' ? '已绑定' : ($qqEffective !== '' ? '使用邮箱 QQ' : '未绑定') ?>
        </span>
    </div>
    <div class="qq-setting">
        <div class="qq-preview">
            <?php
            $previewUser = $user;
            $previewUser['qq'] = $qqEffective;
            render_user_avatar($previewUser, 'avatar avatar-xl');
            ?>
        </div>
        <form method="post" action="<?= e(url('pages/settings.php')) ?>" class="form">
            <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
            <input type="hidden" name="action" value="qq">
            <div class="field">
                <label for="qq">QQ 号（5-12 位数字）</label>
                <input type="text" id="qq" name="qq" inputmode="numeric" pattern="[1-9][0-9]{4,11}"
                       maxlength="12" placeholder="例如 123456789" value="<?= e($qqBound) ?>">
                <?php if ($qqBound === '' && $qqEffective !== ''): ?>
                    <p class="hint">检测到注册邮箱是 QQ 邮箱，未显式绑定时会自动使用邮箱中的 QQ 号作为头像。</p>
                <?php endif; ?>
            </div>
            <div class="form-actions">
                <button type="submit" class="btn btn-primary">保存 QQ 号</button>
                <?php if ($qqBound !== ''): ?>
                    <button type="submit" name="unbind" value="1" class="btn btn-quiet">解绑</button>
                <?php endif; ?>
            </div>
        </form>
    </div>
    <p class="form-hint">头像来源 q.qlogo.cn，加载失败时会回退为名字首字。QQ 号不会以文字形式出现在公开页面。</p>
</section>

<section class="card card-muted">
    <div class="card-head">
        <div><span class="eyebrow">NOTICE</span><h3>说明</h3></div>
    </div>
    <ul class="note-list">
        <li><span class="note-dot"></span>用户名只能在游戏内或这里设置一次，之后不可修改。</li>
        <li><span class="note-dot"></span>网站密码与游戏登录密码是同一个密码。</li>
        <li><span class="note-dot"></span>修改后游戏客户端需要重新登录才会读取新密码。</li>
        <li><span class="note-dot"></span>游戏内注册已关闭，新账号只能通过网站邀请码注册。</li>
    </ul>
</section>

<?php page_end(); ?>
