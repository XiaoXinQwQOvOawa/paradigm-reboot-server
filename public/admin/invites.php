<?php
declare(strict_types=1);

/**
 * 管理后台 · 邀请码。
 */

require_once __DIR__ . '/../includes/bootstrap.php';
require_once __DIR__ . '/../includes/auth.php';
require_once __DIR__ . '/../includes/invite.php';
require_once __DIR__ . '/../includes/layout.php';

$me = require_admin();

if ($_SERVER['REQUEST_METHOD'] === 'POST') {
    if (!csrf_check()) {
        flash_set('error', '会话已过期，请刷新页面后重试');
        redirect(url('admin/invites.php'));
    }

    $action = post_string('action');
    if ($action === 'generate') {
        $count = max(1, min(500, (int)post_string('count', '10')));
        [$ok, $message] = invite_batch_generate($count, (string)$me['id'], post_string('note'));
        flash_set($ok ? 'success' : 'error', $message);
    } elseif ($action === 'delete') {
        [$ok, $message] = invite_batch_delete(post_string('codes'));
        flash_set($ok ? 'success' : 'error', $message);
    } else {
        flash_set('error', '未知操作');
    }
    redirect(url('admin/invites.php'));
}

$status = query_string('status', 'all');
if (!in_array($status, ['all', 'unused', 'used'], true)) {
    $status = 'all';
}
$page = max(1, (int)query_string('page', '1'));
$pageSize = 25;
$total = invite_count($status);
$totalAll = invite_count('all');
$totalUnused = invite_count('unused');
$totalUsed = invite_count('used');
$totalPages = max(1, (int)ceil($total / $pageSize));
$page = min($page, $totalPages);
$invites = invite_list($status, $pageSize, ($page - 1) * $pageSize);

$pageUrl = static function (int $targetPage) use ($status): string {
    $params = ['page' => max(1, $targetPage)];
    if ($status !== 'all') {
        $params['status'] = $status;
    }
    return url('admin/invites.php?' . http_build_query($params));
};
$statusUrl = static function (string $value): string {
    return url('admin/invites.php' . ($value !== 'all' ? '?status=' . rawurlencode($value) : ''));
};

page_start([
    'title'    => '邀请码',
    'heading'  => '邀请码管理',
    'eyebrow'  => 'ADMIN · INVITES',
    'subtitle' => '生成、筛选与删除网站注册邀请码。',
    'active'   => 'admin',
]);
?>

<section class="page-hero">
    <div class="page-hero-main">
        <span class="eyebrow">REGISTRATION CODES</span>
        <h2>控制网站注册入口</h2>
        <p>游戏内注册已经关闭，网站通过邀请码控制新账号。每个邀请码只能使用一次。</p>
    </div>
    <div class="page-hero-side">
        <span class="big-number"><?= (int)$totalUnused ?></span>
        <span class="big-number-label">未使用邀请码</span>
    </div>
    <span class="page-hero-mark" aria-hidden="true">PR</span>
</section>

<?php render_admin_tabs('invites'); ?>

<div class="stat-row stat-row-cards">
    <div class="stat-cell card"><span class="stat-label">全部</span><strong class="stat-number"><?= (int)$totalAll ?></strong></div>
    <div class="stat-cell card"><span class="stat-label">未使用</span><strong class="stat-number accent"><?= (int)$totalUnused ?></strong></div>
    <div class="stat-cell card"><span class="stat-label">已使用</span><strong class="stat-number"><?= (int)$totalUsed ?></strong></div>
</div>

<div class="grid grid-2">
    <section class="card">
        <div class="card-head">
            <div><span class="eyebrow">GENERATE</span><h3>批量生成</h3></div>
            <?= nav_icon('ticket') ?>
        </div>
        <form method="post" action="<?= e(url('admin/invites.php')) ?>" class="form">
            <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
            <input type="hidden" name="action" value="generate">
            <div class="field">
                <label for="count">数量（1-500）</label>
                <input type="number" id="count" name="count" min="1" max="500" value="10" required>
            </div>
            <div class="field">
                <label for="note">备注（可选）</label>
                <input type="text" id="note" name="note" maxlength="100" placeholder="例如：2026 冬季批次">
            </div>
            <div class="form-actions"><button type="submit" class="btn btn-primary">生成邀请码</button></div>
        </form>
    </section>

    <section class="card">
        <div class="card-head">
            <div><span class="eyebrow">DELETE</span><h3>批量删除</h3></div>
            <?= nav_icon('key') ?>
        </div>
        <form method="post" action="<?= e(url('admin/invites.php')) ?>" class="form">
            <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
            <input type="hidden" name="action" value="delete">
            <div class="field">
                <label for="codes">邀请码（逗号或换行分隔，最多 500 个）</label>
                <textarea id="codes" name="codes" rows="5" required placeholder="ABCDEFGHJKLM&#10;NMPQRSTUVWXY"></textarea>
            </div>
            <div class="form-actions"><button type="submit" class="btn btn-danger">删除邀请码</button></div>
        </form>
    </section>
</div>

<section class="card">
    <div class="card-head">
        <div><span class="eyebrow">HISTORY</span><h3>邀请码列表</h3></div>
        <div class="card-head-meta">
            <a class="tier-chip <?= $status === 'all' ? 'is-active' : '' ?>" href="<?= e($statusUrl('all')) ?>">全部 <?= (int)$totalAll ?></a>
            <a class="tier-chip <?= $status === 'unused' ? 'is-active' : '' ?>" href="<?= e($statusUrl('unused')) ?>">未使用 <?= (int)$totalUnused ?></a>
            <a class="tier-chip <?= $status === 'used' ? 'is-active' : '' ?>" href="<?= e($statusUrl('used')) ?>">已使用 <?= (int)$totalUsed ?></a>
        </div>
    </div>

    <?php if ($invites === []): ?>
        <?php render_empty_state('还没有邀请码', '在上方生成第一批邀请码。', 'ticket'); ?>
    <?php else: ?>
        <div class="table-wrap">
            <table class="table">
                <thead><tr><th>邀请码</th><th>备注</th><th>状态</th><th>使用者</th><th>创建时间</th><th>复制</th></tr></thead>
                <tbody>
                <?php foreach ($invites as $invite): ?>
                    <tr>
                        <td class="mono"><?= e((string)$invite['code']) ?></td>
                        <td class="muted-cell"><?= e((string)$invite['note']) ?></td>
                        <td>
                            <?php if ($invite['used_by'] === null): ?>
                                <span class="status-dot is-ok">未使用</span>
                            <?php else: ?>
                                <span class="status-dot is-banned">已使用</span>
                            <?php endif; ?>
                        </td>
                        <td>
                            <?php if ($invite['used_by_name'] !== null && (string)$invite['used_by_name'] !== ''): ?>
                                <?= e((string)$invite['used_by_name']) ?>
                                <span class="player-sub"><?= e(format_dt($invite['used_at'])) ?></span>
                            <?php else: ?>
                                <span class="muted-cell">—</span>
                            <?php endif; ?>
                        </td>
                        <td class="muted-cell"><?= e(format_dt($invite['created_at'])) ?></td>
                        <td>
                            <button type="button" class="btn btn-quiet btn-sm copy-btn" data-copy="<?= e((string)$invite['code']) ?>">
                                <?= nav_icon('copy') ?><span>复制</span>
                            </button>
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
        <div><span class="eyebrow">NOTICE</span><h3>说明</h3></div>
    </div>
    <ul class="note-list">
        <li><span class="note-dot"></span>邀请码由 12 位大写字母数字组成，去掉了容易混淆的 0/O/1/I。</li>
        <li><span class="note-dot"></span>注册成功后才算占用；注册失败会保留邀请码。</li>
        <li><span class="note-dot"></span>把 public/config.php 的 invite_required 设为 false 可以临时关闭邀请码限制。</li>
    </ul>
</section>

<?php page_end(); ?>
