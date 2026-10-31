<?php
declare(strict_types=1);

/**
 * 管理后台 · 网站通知。
 */

require_once __DIR__ . '/../includes/bootstrap.php';
require_once __DIR__ . '/../includes/auth.php';
require_once __DIR__ . '/../includes/notification.php';
require_once __DIR__ . '/../includes/layout.php';

$me = require_admin();

if ($_SERVER['REQUEST_METHOD'] === 'POST') {
    if (!csrf_check()) {
        flash_set('error', '会话已过期，请刷新页面后重试');
        redirect(url('admin/notifications.php'));
    }

    $action = post_string('action');
    if ($action === 'create') {
        [$ok, $message] = notification_create(post_string('title'), post_string('body'), (string)$me['id']);
        flash_set($ok ? 'success' : 'error', $message);
    } elseif ($action === 'toggle') {
        $id = (int)post_string('id', '0');
        $active = post_string('active') === '1';
        $ok = $id > 0 && notification_set_active($id, $active);
        flash_set($ok ? 'success' : 'error', $ok ? ($active ? '通知已启用' : '通知已停用') : '操作失败');
    } elseif ($action === 'delete') {
        $id = (int)post_string('id', '0');
        $deleted = $id > 0 && notification_delete($id);
        flash_set($deleted ? 'success' : 'error', $deleted ? '通知已删除' : '删除失败');
    } else {
        flash_set('error', '未知操作');
    }
    redirect(url('admin/notifications.php'));
}

$page = max(1, (int)query_string('page', '1'));
$pageSize = 20;
$total = notification_admin_count();
$activeTotal = notification_active_count();
$totalPages = max(1, (int)ceil($total / $pageSize));
$page = min($page, $totalPages);
$items = notification_admin_list($pageSize, ($page - 1) * $pageSize);
$pageUrl = static fn(int $targetPage): string => url('admin/notifications.php?page=' . max(1, $targetPage));

page_start([
    'title'    => '通知管理',
    'heading'  => '通知管理',
    'eyebrow'  => 'ADMIN · NOTIFICATIONS',
    'subtitle' => '发布网站公告，玩家会在右上角铃铛中看到。',
    'active'   => 'admin',
]);
?>

<section class="page-hero">
    <div class="page-hero-main">
        <span class="eyebrow">ANNOUNCEMENTS</span>
        <h2>向所有玩家发布通知</h2>
        <p>通知会显示在网站右上角的铃铛里；玩家可以手动标记为已读。停用后不再展示，但历史记录会保留。</p>
    </div>
    <div class="page-hero-side">
        <span class="big-number"><?= (int)$activeTotal ?></span>
        <span class="big-number-label">条启用中的通知</span>
    </div>
    <span class="page-hero-mark" aria-hidden="true">PR</span>
</section>

<?php render_admin_tabs('notifications'); ?>

<div class="stat-row stat-row-cards">
    <div class="stat-cell card"><span class="stat-label">通知总数</span><strong class="stat-number"><?= (int)$total ?></strong></div>
    <div class="stat-cell card"><span class="stat-label">启用中</span><strong class="stat-number accent"><?= (int)$activeTotal ?></strong></div>
    <div class="stat-cell card"><span class="stat-label">已停用</span><strong class="stat-number"><?= max(0, $total - $activeTotal) ?></strong></div>
</div>

<section class="card">
    <div class="card-head">
        <div><span class="eyebrow">PUBLISH</span><h3>发布新通知</h3></div>
        <?= nav_icon('megaphone') ?>
    </div>
    <form method="post" action="<?= e(url('admin/notifications.php')) ?>" class="form">
        <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
        <input type="hidden" name="action" value="create">
        <div class="field">
            <label for="title">标题（1-60 个字符）</label>
            <input type="text" id="title" name="title" maxlength="60" required placeholder="例如：服务器维护通知">
        </div>
        <div class="field">
            <label for="body">内容（1-1000 个字符）</label>
            <textarea id="body" name="body" rows="5" maxlength="1000" required placeholder="写清楚时间、影响范围和需要玩家注意的事项。"></textarea>
        </div>
        <div class="form-actions"><button type="submit" class="btn btn-primary">发布通知</button></div>
    </form>
</section>

<section class="card">
    <div class="card-head">
        <div><span class="eyebrow">HISTORY</span><h3>通知列表</h3></div>
        <span class="pill"><?= (int)$total ?> 条</span>
    </div>
    <?php if ($items === []): ?>
        <?php render_empty_state('还没有通知', '在上方发布第一条通知。', 'megaphone'); ?>
    <?php else: ?>
        <div class="table-wrap">
            <table class="table">
                <thead><tr><th>ID</th><th>标题 / 内容</th><th>发布者</th><th>发布时间</th><th>已读</th><th>状态</th><th>操作</th></tr></thead>
                <tbody>
                <?php foreach ($items as $item): ?>
                    <?php
                    $bodyText = (string)$item['body'];
                    $bodyShort = function_exists('mb_strlen') && mb_strlen($bodyText) > 80
                        ? mb_substr($bodyText, 0, 80) . '…'
                        : (strlen($bodyText) > 80 ? substr($bodyText, 0, 80) . '…' : $bodyText);
                    $isActive = (int)$item['is_active'] === 1;
                    ?>
                    <tr>
                        <td class="mono"><?= (int)$item['id'] ?></td>
                        <td>
                            <strong><?= e((string)$item['title']) ?></strong>
                            <div class="muted-cell notify-admin-body"><?= e($bodyShort) ?></div>
                        </td>
                        <td><?= (string)($item['creator_name'] ?? '') !== '' ? e((string)$item['creator_name']) : '已删除用户' ?></td>
                        <td class="muted-cell"><?= e(format_dt((string)$item['created_at'])) ?></td>
                        <td class="mono"><?= (int)$item['read_count'] ?></td>
                        <td><span class="status-dot <?= $isActive ? 'is-ok' : 'is-banned' ?>"><?= $isActive ? '启用' : '停用' ?></span></td>
                        <td>
                            <div class="inline-actions">
                                <form method="post" action="<?= e(url('admin/notifications.php')) ?>" class="inline-form">
                                    <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
                                    <input type="hidden" name="action" value="toggle">
                                    <input type="hidden" name="id" value="<?= (int)$item['id'] ?>">
                                    <input type="hidden" name="active" value="<?= $isActive ? '0' : '1' ?>">
                                    <button type="submit" class="btn btn-quiet btn-sm"><?= $isActive ? '停用' : '启用' ?></button>
                                </form>
                                <form method="post" action="<?= e(url('admin/notifications.php')) ?>" class="inline-form">
                                    <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
                                    <input type="hidden" name="action" value="delete">
                                    <input type="hidden" name="id" value="<?= (int)$item['id'] ?>">
                                    <button type="submit" class="btn btn-danger btn-sm" onclick="return confirm('确认删除这条通知及其已读记录？')">删除</button>
                                </form>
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

<?php page_end(); ?>
