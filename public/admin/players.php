<?php
declare(strict_types=1);

/**
 * 管理后台 · 玩家工具。
 */

require_once __DIR__ . '/../includes/bootstrap.php';
require_once __DIR__ . '/../includes/auth.php';
require_once __DIR__ . '/../includes/admin.php';
require_once __DIR__ . '/../includes/layout.php';

$me = require_admin();

if ($_SERVER['REQUEST_METHOD'] === 'POST') {
    $targetId = post_string('user_id');
    $back = url('admin/players.php?id=' . rawurlencode($targetId));

    if (!csrf_check()) {
        flash_set('error', '会话已过期，请刷新页面后重试');
        redirect($back);
    }

    $target = $targetId !== '' ? user_find_by_id($targetId) : null;
    if ($target === null) {
        flash_set('error', '该用户不存在');
        redirect(url('admin/players.php'));
    }

    $action = post_string('action');
    if ($action === 'economy') {
        $ac = max(1, min(100000, (int)post_string('ac', '1')));
        $dp = max(1, min(100000, (int)post_string('dp', '1')));
        $navi = max(1, min(1000000, (int)post_string('navi', '1')));
        user_set_economy($targetId, $ac, $dp, $navi);
        flash_set('success', '货币已更新（重新登录游戏后生效）');
    } elseif ($action === 'password') {
        $password = (string)($_POST['password'] ?? '');
        if (strlen($password) < 8 || strlen($password) > 32) {
            flash_set('error', '密码长度需为 8-32 个字符');
        } else {
            user_set_password($targetId, $password);
            flash_set('success', '密码已重置');
        }
    } elseif ($action === 'username') {
        [$ok, $message] = user_set_username($targetId, post_string('username'));
        flash_set($ok ? 'success' : 'error', $message);
    } elseif ($action === 'ban') {
        $days = max(0, min(3650, (int)post_string('days', '0')));
        admin_ban_user($targetId, $days, post_string('reason'));
        flash_set('success', $days > 0 ? '已封禁网站访问 ' . $days . ' 天' : '已永久封禁网站访问');
    } elseif ($action === 'unban') {
        admin_unban_user($targetId);
        flash_set('success', '已解除网站封禁');
    } elseif ($action === 'recalc') {
        $rating = recalculate_user_rating($targetId);
        flash_set('success', 'Rating 已重新计算：' . format_rating($rating));
    } elseif ($action === 'delete_play') {
        $ok = delete_play(post_string('play_id'), $targetId);
        flash_set($ok ? 'success' : 'error', $ok ? '成绩已删除，Rating 已重新计算' : '成绩不存在');
    } else {
        flash_set('error', '未知操作');
    }
    redirect($back);
}

$q = query_string('q');
$id = query_string('id');
$results = $q !== '' ? admin_user_list($q, 20, 0) : [];
$target = $id !== '' ? user_find_by_id($id) : null;
$rank = null;
$best = [];
$recent = [];
$playStats = ['total_plays' => 0, 'total_charts' => 0, 'best_rating' => 0];
$historyCount = 0;

if ($target !== null) {
    $target = ranking_attach_user_meta([$target])[0];
    $rank = user_rank($target);
    $best = play_best((string)$target['id']);
    $recent = play_recent((string)$target['id'], 30);
    $playStats = play_stats((string)$target['id']);
    $stmt = app_db()->prepare('SELECT COUNT(*) FROM rating_history WHERE user_id = ?');
    $stmt->execute([(string)$target['id']]);
    $historyCount = (int)$stmt->fetchColumn();
}

page_start([
    'title'    => '玩家工具',
    'heading'  => '玩家工具',
    'eyebrow'  => 'ADMIN · PLAYERS',
    'subtitle' => '查询玩家、调整货币、修改密码、封禁或删除成绩。',
    'active'   => 'admin',
]);
?>

<section class="page-hero">
    <div class="page-hero-main">
        <span class="eyebrow">PLAYER TOOLS</span>
        <h2>管理单个玩家</h2>
        <p>通过用户名、邮箱或 UID 查找玩家，然后调整货币、密码、封禁状态与成绩。</p>
    </div>
    <div class="page-hero-side">
        <span class="big-number"><?= $playStats['total_plays'] ?></span>
        <span class="big-number-label">当前玩家游玩次数</span>
    </div>
    <span class="page-hero-mark" aria-hidden="true">PR</span>
</section>

<?php render_admin_tabs('players'); ?>

<section class="card">
    <div class="card-head">
        <div><span class="eyebrow">SEARCH</span><h3>查找玩家</h3></div>
    </div>
    <form class="filter-bar" method="get" action="<?= e(url('admin/players.php')) ?>">
        <label class="search-box">
            <?= nav_icon('search') ?>
            <input type="search" name="q" value="<?= e($q) ?>" placeholder="UID #1 / 用户名 / 邮箱">
        </label>
        <button type="submit" class="btn btn-ghost">搜索</button>
    </form>

    <?php if ($q !== ''): ?>
        <?php if ($results === []): ?>
            <?php render_empty_state('没有找到玩家', '换一个关键词再试试。', 'users'); ?>
        <?php else: ?>
            <div class="table-wrap">
                <table class="table table-compact">
                    <thead><tr><th>UID</th><th>玩家</th><th>Rating</th><th>操作</th></tr></thead>
                    <tbody>
                    <?php foreach ($results as $row): ?>
                        <tr>
                            <td class="mono"><?= e(user_uid_label($row)) ?></td>
                            <td><?= e(user_display_name($row)) ?> <span class="player-sub"><?= e((string)$row['email']) ?></span></td>
                            <td><?= e(format_rating((int)$row['rating'])) ?></td>
                            <td><a class="btn btn-quiet btn-sm" href="<?= e(url('admin/players.php?id=' . rawurlencode((string)$row['id']))) ?>">选择</a></td>
                        </tr>
                    <?php endforeach; ?>
                    </tbody>
                </table>
            </div>
        <?php endif; ?>
    <?php endif; ?>
</section>

<?php if ($target !== null): ?>
    <section class="profile-hero">
        <div class="profile-hero-main">
            <?php render_user_avatar($target, 'avatar avatar-xl'); ?>
            <div class="profile-hero-copy">
                <span class="eyebrow">PLAYER TOOL</span>
                <h2><?= e(user_display_name($target)) ?>
                    <?php if (!empty($target['is_admin'])): ?><span class="mini-badge">ADMIN</span><?php endif; ?>
                    <?php if (!empty($target['is_banned'])): ?><span class="mini-badge is-warn">已封禁</span><?php endif; ?>
                </h2>
                <p>UID <?= e(user_uid_label($target)) ?> · <?= e((string)$target['email']) ?> · 注册于 <?= e(format_dt((string)$target['created_at'])) ?></p>
                <div class="profile-hero-links">
                    <a class="text-link" href="<?= e(url('pages/player.php?id=' . rawurlencode((string)$target['id']))) ?>"><?= nav_icon('arrow') ?> 公开档案</a>
                </div>
            </div>
        </div>
        <div class="profile-hero-side">
            <?php render_rating_plate((int)$target['rating'], 'lg'); ?>
            <div class="profile-rank-line">
                <span>名次</span>
                <?php render_rank_badge($rank, 'lg'); ?>
            </div>
        </div>
        <span class="profile-mark" aria-hidden="true">PR</span>
    </section>

    <div class="stat-row stat-row-cards">
        <div class="stat-cell card"><span class="stat-label">游玩次数</span><strong class="stat-number"><?= (int)$playStats['total_plays'] ?></strong></div>
        <div class="stat-cell card"><span class="stat-label">游玩谱面</span><strong class="stat-number"><?= (int)$playStats['total_charts'] ?></strong></div>
        <div class="stat-cell card"><span class="stat-label">最高单曲 Rating</span><strong class="stat-number"><?= e(format_play_rating((int)$playStats['best_rating'])) ?></strong></div>
        <div class="stat-cell card"><span class="stat-label">Rating 记录</span><strong class="stat-number"><?= (int)$historyCount ?></strong></div>
    </div>

    <div class="grid grid-2">
        <section class="card">
            <div class="card-head"><div><span class="eyebrow">ECONOMY</span><h3>货币</h3></div></div>
            <form method="post" action="<?= e(url('admin/players.php')) ?>" class="form">
                <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
                <input type="hidden" name="user_id" value="<?= e((string)$target['id']) ?>">
                <input type="hidden" name="action" value="economy">
                <div class="field-row">
                    <div class="field"><label for="ac">AC（1-100000）</label><input type="number" id="ac" name="ac" min="1" max="100000" value="<?= (int)$target['eco']['ac'] ?>" required></div>
                    <div class="field"><label for="dp">DP（1-100000）</label><input type="number" id="dp" name="dp" min="1" max="100000" value="<?= (int)$target['eco']['dp'] ?>" required></div>
                    <div class="field"><label for="navi">NAVI（1-1000000）</label><input type="number" id="navi" name="navi" min="1" max="1000000" value="<?= (int)$target['eco']['navi'] ?>" required></div>
                </div>
                <div class="form-actions"><button type="submit" class="btn btn-primary">保存货币</button></div>
            </form>
        </section>

        <section class="card">
            <div class="card-head"><div><span class="eyebrow">PASSWORD</span><h3>重置密码</h3></div></div>
            <form method="post" action="<?= e(url('admin/players.php')) ?>" class="form">
                <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
                <input type="hidden" name="user_id" value="<?= e((string)$target['id']) ?>">
                <input type="hidden" name="action" value="password">
                <div class="field">
                    <label for="password">新密码（8-32 个字符）</label>
                    <input type="password" id="password" name="password" minlength="8" maxlength="32" required autocomplete="new-password">
                </div>
                <div class="form-actions"><button type="submit" class="btn btn-primary">重置密码</button></div>
            </form>
        </section>
    </div>

    <div class="grid grid-2">
        <section class="card">
            <div class="card-head"><div><span class="eyebrow">USERNAME</span><h3>用户名</h3></div></div>
            <form method="post" action="<?= e(url('admin/players.php')) ?>" class="form">
                <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
                <input type="hidden" name="user_id" value="<?= e((string)$target['id']) ?>">
                <input type="hidden" name="action" value="username">
                <div class="field">
                    <label for="username">新用户名（1-32 个字符）</label>
                    <input type="text" id="username" name="username" maxlength="32" required value="<?= e((string)$target['username']) ?>">
                    <p class="hint">会自动分配同用户名下最小的 #编号，并标记为已设置用户名。</p>
                </div>
                <div class="form-actions"><button type="submit" class="btn btn-primary">保存用户名</button></div>
            </form>
        </section>

        <section class="card">
            <div class="card-head"><div><span class="eyebrow">BAN</span><h3>网站封禁</h3></div></div>
            <form method="post" action="<?= e(url('admin/players.php')) ?>" class="form">
                <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
                <input type="hidden" name="user_id" value="<?= e((string)$target['id']) ?>">
                <input type="hidden" name="action" value="ban">
                <div class="field-row">
                    <div class="field"><label for="days">天数（0 = 永久）</label><input type="number" id="days" name="days" min="0" max="3650" value="7"></div>
                    <div class="field grow"><label for="reason">原因</label><input type="text" id="reason" name="reason" maxlength="255" placeholder="可选"></div>
                </div>
                <div class="form-actions">
                    <button type="submit" class="btn btn-danger">封禁网站访问</button>
                </div>
            </form>
            <div class="form-actions" style="margin-top:10px">
                <form method="post" action="<?= e(url('admin/players.php')) ?>" class="inline-form">
                    <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
                    <input type="hidden" name="user_id" value="<?= e((string)$target['id']) ?>">
                    <input type="hidden" name="action" value="unban">
                    <button type="submit" class="btn btn-quiet">解除封禁</button>
                </form>
                <form method="post" action="<?= e(url('admin/players.php')) ?>" class="inline-form">
                    <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
                    <input type="hidden" name="user_id" value="<?= e((string)$target['id']) ?>">
                    <input type="hidden" name="action" value="recalc">
                    <button type="submit" class="btn btn-ghost">重算 Rating</button>
                </form>
            </div>
            <p class="form-hint">网站封禁不会封禁游戏账号；封禁后该玩家的网站会话会在下次访问时失效。</p>
        </section>
    </div>

    <section class="card">
        <div class="card-head">
            <div><span class="eyebrow">RECENT PLAYS</span><h3>最近成绩</h3></div>
            <span class="pill"><?= count($recent) ?> 条</span>
        </div>
        <?php if ($recent === []): ?>
            <?php render_empty_state('没有成绩', '', 'chart'); ?>
        <?php else: ?>
            <div class="table-wrap">
                <table class="table table-compact">
                    <thead><tr><th>曲目</th><th>难度</th><th>分数</th><th>单曲 Rating</th><th>时间</th><th>操作</th></tr></thead>
                    <tbody>
                    <?php foreach ($recent as $play): ?>
                        <tr>
                            <td><?= e($play['chart']['title']) ?></td>
                            <td><span class="diff-badge diff-<?= e($play['chart']['difficulty']) ?>"><?= e($play['chart']['difficulty_label']) ?></span></td>
                            <td class="mono"><?= e($play['score_text']) ?></td>
                            <td><?= e($play['play_rating']) ?></td>
                            <td class="muted-cell"><?= e(format_dt($play['created_at'])) ?></td>
                            <td>
                                <form method="post" action="<?= e(url('admin/players.php')) ?>" class="inline-form">
                                    <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
                                    <input type="hidden" name="user_id" value="<?= e((string)$target['id']) ?>">
                                    <input type="hidden" name="action" value="delete_play">
                                    <input type="hidden" name="play_id" value="<?= e((string)$play['id']) ?>">
                                    <button type="submit" class="btn btn-danger btn-sm" onclick="return confirm('确认删除这条成绩并重算 Rating？')">删除</button>
                                </form>
                            </td>
                        </tr>
                    <?php endforeach; ?>
                    </tbody>
                </table>
            </div>
        <?php endif; ?>
    </section>
<?php endif; ?>

<?php page_end(); ?>
