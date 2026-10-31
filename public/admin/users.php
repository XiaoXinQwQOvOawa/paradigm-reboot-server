<?php
declare(strict_types=1);

/**
 * 管理后台 · 用户管理。
 */

require_once __DIR__ . '/../includes/bootstrap.php';
require_once __DIR__ . '/../includes/auth.php';
require_once __DIR__ . '/../includes/admin.php';
require_once __DIR__ . '/../includes/layout.php';

$me = require_admin();

if ($_SERVER['REQUEST_METHOD'] === 'POST') {
    $q = post_string('q');
    $back = url('admin/users.php' . ($q !== '' ? '?q=' . rawurlencode($q) : ''));

    if (!csrf_check()) {
        flash_set('error', '会话已过期，请刷新页面后重试');
        redirect($back);
    }

    $action = post_string('action');
    $targetId = post_string('user_id');
    $target = $targetId !== '' ? user_find_by_id($targetId) : null;

    if ($target === null) {
        flash_set('error', '该用户不存在');
        redirect($back);
    }

    $isSelf = (string)$target['id'] === (string)$me['id'];

    if ($action === 'delete_user') {
        if ($isSelf) {
            flash_set('error', '不能删除当前登录的管理员账号');
        } else {
            [$ok, $message] = admin_delete_user($targetId);
            flash_set($ok ? 'success' : 'error', $message);
        }
    } elseif ($action === 'grant_admin') {
        admin_set_admin($targetId, true);
        flash_set('success', '已设为管理员');
    } elseif ($action === 'revoke_admin') {
        if ($isSelf) {
            flash_set('error', '不能取消当前登录账号的管理员权限');
        } else {
            admin_set_admin($targetId, false);
            flash_set('success', '已取消管理员');
        }
    } elseif ($action === 'ban') {
        $days = max(0, min(3650, (int)post_string('days', '0')));
        admin_ban_user($targetId, $days, post_string('reason'));
        flash_set('success', $days > 0 ? '已封禁网站访问 ' . $days . ' 天' : '已永久封禁网站访问');
    } elseif ($action === 'unban') {
        admin_unban_user($targetId);
        flash_set('success', '已解除网站封禁');
    } else {
        flash_set('error', '未知操作');
    }
    redirect($back);
}

$q = query_string('q');
$page = max(1, (int)query_string('page', '1'));
$pageSize = 20;
$total = admin_user_count($q);
$totalPages = max(1, (int)ceil($total / $pageSize));
$page = min($page, $totalPages);
$offset = ($page - 1) * $pageSize;
$users = admin_user_list($q, $pageSize, $offset);

$pageUrl = static function (int $targetPage) use ($q): string {
    $params = ['page' => max(1, $targetPage)];
    if ($q !== '') {
        $params['q'] = $q;
    }
    return url('admin/users.php?' . http_build_query($params));
};

page_start([
    'title'    => '用户管理',
    'heading'  => '用户管理',
    'eyebrow'  => 'ADMIN · USERS',
    'subtitle' => '搜索玩家、封禁账号或删除账号。',
    'active'   => 'admin',
]);
?>

<section class="page-hero">
    <div class="page-hero-main">
        <span class="eyebrow">USER DATABASE</span>
        <h2>管理服务器玩家</h2>
        <p>删除账号会清理该用户在主库中的关联数据，并释放其使用过的邀请码。此操作不可恢复。</p>
    </div>
    <div class="page-hero-side">
        <span class="big-number"><?= (int)$total ?></span>
        <span class="big-number-label">条结果</span>
    </div>
    <span class="page-hero-mark" aria-hidden="true">PR</span>
</section>

<?php render_admin_tabs('users'); ?>

<section class="card">
    <div class="card-head">
        <div><span class="eyebrow">SEARCH</span><h3>查找玩家</h3></div>
        <span class="pill"><?= (int)$total ?> 条结果</span>
    </div>

    <form class="filter-bar" method="get" action="<?= e(url('admin/users.php')) ?>">
        <label class="search-box">
            <?= nav_icon('search') ?>
            <input type="search" name="q" value="<?= e($q) ?>" placeholder="UID #1 / 用户名 / 邮箱">
        </label>
        <button type="submit" class="btn btn-ghost">搜索</button>
        <?php if ($q !== ''): ?>
            <a class="btn btn-quiet" href="<?= e(url('admin/users.php')) ?>">重置</a>
        <?php endif; ?>
    </form>

    <?php if ($users === []): ?>
        <?php render_empty_state('没有找到玩家', $q !== '' ? '换一个关键词再试试。' : '数据库里还没有用户。', 'users'); ?>
    <?php else: ?>
        <div class="table-wrap">
            <table class="table">
                <thead>
                <tr><th>UID</th><th>玩家</th><th>Rating</th><th>段位</th><th>状态</th><th>注册时间</th><th>操作</th></tr>
                </thead>
                <tbody>
                <?php foreach ($users as $target): ?>
                    <?php $isSelf = (string)$target['id'] === (string)$me['id']; ?>
                    <tr class="<?= $isSelf ? 'is-me' : '' ?>">
                        <td class="mono"><?= e(user_uid_label($target)) ?></td>
                        <td>
                            <span class="player-cell">
                                <?php render_user_avatar($target, 'avatar avatar-xs'); ?>
                                <a class="player-name" href="<?= e(url('pages/player.php?id=' . rawurlencode((string)$target['id']))) ?>">
                                    <?= e(user_display_name($target)) ?>
                                </a>
                                <?php if (!empty($target['is_admin'])): ?><span class="mini-badge">ADMIN</span><?php endif; ?>
                                <?php if ($isSelf): ?><span class="mini-badge is-muted">你</span><?php endif; ?>
                            </span>
                            <span class="player-email"><?= e((string)$target['email']) ?></span>
                        </td>
                        <td><?php render_rating_plate((int)$target['rating'], 'sm'); ?></td>
                        <td><?php render_frame_chip($target['frame']); ?></td>
                        <td>
                            <?php if (!empty($target['is_banned'])): ?>
                                <span class="status-dot is-banned">已封禁</span>
                            <?php else: ?>
                                <span class="status-dot is-ok">正常</span>
                            <?php endif; ?>
                        </td>
                        <td class="muted-cell"><?= e(format_date_value((string)$target['created_at'])) ?></td>
                        <td>
                            <div class="inline-actions">
                                <?php if (!empty($target['is_admin'])): ?>
                                    <?php if (!$isSelf): ?>
                                        <form method="post" action="<?= e(url('admin/users.php')) ?>" class="inline-form">
                                            <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
                                            <input type="hidden" name="action" value="revoke_admin">
                                            <input type="hidden" name="user_id" value="<?= e((string)$target['id']) ?>">
                                            <input type="hidden" name="q" value="<?= e($q) ?>">
                                            <button type="submit" class="btn btn-quiet btn-sm">取消管理</button>
                                        </form>
                                    <?php endif; ?>
                                <?php else: ?>
                                    <form method="post" action="<?= e(url('admin/users.php')) ?>" class="inline-form">
                                        <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
                                        <input type="hidden" name="action" value="grant_admin">
                                        <input type="hidden" name="user_id" value="<?= e((string)$target['id']) ?>">
                                        <input type="hidden" name="q" value="<?= e($q) ?>">
                                        <button type="submit" class="btn btn-quiet btn-sm">设为管理</button>
                                    </form>
                                <?php endif; ?>

                                <?php if (!empty($target['is_banned'])): ?>
                                    <form method="post" action="<?= e(url('admin/users.php')) ?>" class="inline-form">
                                        <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
                                        <input type="hidden" name="action" value="unban">
                                        <input type="hidden" name="user_id" value="<?= e((string)$target['id']) ?>">
                                        <input type="hidden" name="q" value="<?= e($q) ?>">
                                        <button type="submit" class="btn btn-quiet btn-sm">解封</button>
                                    </form>
                                <?php else: ?>
                                    <form method="post" action="<?= e(url('admin/users.php')) ?>" class="inline-form">
                                        <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
                                        <input type="hidden" name="action" value="ban">
                                        <input type="hidden" name="user_id" value="<?= e((string)$target['id']) ?>">
                                        <input type="hidden" name="q" value="<?= e($q) ?>">
                                        <input type="hidden" name="days" value="7">
                                        <button type="submit" class="btn btn-quiet btn-sm">封禁 7 天</button>
                                    </form>
                                <?php endif; ?>

                                <?php if (!$isSelf): ?>
                                    <form method="post" action="<?= e(url('admin/users.php')) ?>" class="inline-form">
                                        <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
                                        <input type="hidden" name="action" value="delete_user">
                                        <input type="hidden" name="user_id" value="<?= e((string)$target['id']) ?>">
                                        <input type="hidden" name="q" value="<?= e($q) ?>">
                                        <button type="submit" class="btn btn-danger btn-sm"
                                                onclick="return confirm('确认删除该账号及其全部数据？此操作不可恢复！')">删除</button>
                                    </form>
                                <?php endif; ?>
                            </div>
                        </td>
                    </tr>
                <?php endforeach; ?>
                </tbody>
            </table>
        </div>

        <?php render_pagination($page, $totalPages, $pageUrl); ?>
    <?php endif; ?>
</section>

<section class="card card-muted">
    <div class="card-head">
        <div><span class="eyebrow">DANGER ZONE</span><h3>删除账号说明</h3></div>
    </div>
    <ul class="note-list">
        <li><span class="note-dot"></span>清理 users、play_results、user_saves、rank_plays、battle_participations、rating_history 等关联数据。</li>
        <li><span class="note-dot"></span>该账号使用过的邀请码会恢复为未使用。</li>
        <li><span class="note-dot"></span>不能删除当前登录的管理员账号。</li>
        <li><span class="note-dot"></span>网站封禁只影响网站登录，不会直接封禁游戏账号。</li>
    </ul>
</section>

<?php page_end(); ?>
