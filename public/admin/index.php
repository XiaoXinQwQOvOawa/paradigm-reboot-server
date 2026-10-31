<?php
declare(strict_types=1);

/**
 * 管理后台 · 总览。
 */

require_once __DIR__ . '/../includes/bootstrap.php';
require_once __DIR__ . '/../includes/auth.php';
require_once __DIR__ . '/../includes/admin.php';
require_once __DIR__ . '/../includes/invite.php';
require_once __DIR__ . '/../includes/notification.php';
require_once __DIR__ . '/../includes/layout.php';

$me = require_admin();
$stats = admin_stats();
$recentPlayers = recent_users(6);
$topPlayers = ranking_fetch(5, 0);
$notificationCount = notification_admin_count();
$notificationActive = notification_active_count();
$inviteUnused = invite_count('unused');

page_start([
    'title'    => '管理后台',
    'heading'  => '管理后台',
    'eyebrow'  => 'ADMIN · OVERVIEW',
    'subtitle' => '服务器数据、邀请码与用户管理的入口。',
    'active'   => 'admin',
]);
?>

<section class="page-hero">
    <div class="page-hero-main">
        <span class="eyebrow">PARADIGM ADMIN</span>
        <h2>后台总览</h2>
        <p>这里集中展示服务器概况。邀请码、用户、通知与玩家工具已经拆分为独立页面。</p>
    </div>
    <div class="page-hero-side">
        <span class="big-number"><?= (int)$stats['users_total'] ?></span>
        <span class="big-number-label">注册用户</span>
    </div>
    <span class="page-hero-mark" aria-hidden="true">PR</span>
</section>

<?php render_admin_tabs('overview'); ?>

<div class="stat-row stat-row-cards">
    <div class="stat-cell card"><span class="stat-label">参与排行</span><strong class="stat-number"><?= (int)$stats['users_ranked'] ?></strong></div>
    <div class="stat-cell card"><span class="stat-label">管理员</span><strong class="stat-number"><?= (int)$stats['admins_total'] ?></strong></div>
    <div class="stat-cell card"><span class="stat-label">未使用邀请码</span><strong class="stat-number accent"><?= (int)$inviteUnused ?></strong></div>
    <div class="stat-cell card"><span class="stat-label">最高 Rating</span><strong class="stat-number"><?= e(format_rating((int)$stats['max_rating'])) ?></strong></div>
</div>

<div class="grid grid-2">
    <section class="card">
        <div class="card-head">
            <div><span class="eyebrow">NEWEST</span><h3>最近注册</h3></div>
            <a class="text-link" href="<?= e(url('admin/users.php')) ?>">用户管理 <?= nav_icon('arrow') ?></a>
        </div>
        <?php if ($recentPlayers === []): ?>
            <?php render_empty_state('还没有注册用户', '等第一位玩家注册后，这里会出现记录。', 'users'); ?>
        <?php else: ?>
            <div class="table-wrap">
                <table class="table table-compact">
                    <thead><tr><th>玩家</th><th>Rating</th><th>注册时间</th></tr></thead>
                    <tbody>
                    <?php foreach ($recentPlayers as $player): ?>
                        <tr>
                            <td>
                                <span class="player-cell">
                                    <?php render_user_avatar($player, 'avatar avatar-xs'); ?>
                                    <a class="player-name" href="<?= e(url('pages/player.php?id=' . rawurlencode((string)$player['id']))) ?>">
                                        <?= e(user_display_name($player)) ?>
                                    </a>
                                </span>
                            </td>
                            <td><?php render_rating_plate((int)$player['rating'], 'sm'); ?></td>
                            <td class="muted-cell"><?= e(format_date_value((string)$player['created_at'])) ?></td>
                        </tr>
                    <?php endforeach; ?>
                    </tbody>
                </table>
            </div>
        <?php endif; ?>
    </section>

    <section class="card">
        <div class="card-head">
            <div><span class="eyebrow">TOP PLAYERS</span><h3>Rating 前五</h3></div>
            <a class="text-link" href="<?= e(url('pages/ranking.php')) ?>">排行榜 <?= nav_icon('arrow') ?></a>
        </div>
        <?php if ($topPlayers === []): ?>
            <?php render_empty_state('榜单还是空的', '没有玩家上榜。', 'trophy'); ?>
        <?php else: ?>
            <ol class="rank-mini-list">
                <?php foreach ($topPlayers as $player): ?>
                    <li>
                        <a class="rank-mini-item" href="<?= e(url('pages/player.php?id=' . rawurlencode((string)$player['id']))) ?>">
                            <?php render_rank_badge((int)$player['rank_no'], 'sm'); ?>
                            <span class="rank-mini-main">
                                <span class="rank-mini-name"><?= e(user_display_name($player)) ?></span>
                                <span class="rank-mini-meta"><?= e(rating_frame_label($player['frame'])) ?></span>
                            </span>
                            <?php render_rating_plate((int)$player['rating'], 'sm'); ?>
                        </a>
                    </li>
                <?php endforeach; ?>
            </ol>
        <?php endif; ?>
    </section>
</div>

<section class="card">
    <div class="card-head">
        <div><span class="eyebrow">MANAGE</span><h3>管理入口</h3></div>
    </div>
    <div class="quick-grid">
        <a class="quick-link" href="<?= e(url('admin/invites.php')) ?>">
            <span class="quick-icon"><?= nav_icon('ticket') ?></span>
            <span><strong>邀请码</strong><small>生成 / 删除 / 使用情况</small></span>
        </a>
        <a class="quick-link" href="<?= e(url('admin/users.php')) ?>">
            <span class="quick-icon"><?= nav_icon('users') ?></span>
            <span><strong>用户管理</strong><small>搜索 / 封禁 / 删除</small></span>
        </a>
        <a class="quick-link" href="<?= e(url('admin/notifications.php')) ?>">
            <span class="quick-icon"><?= nav_icon('megaphone') ?></span>
            <span><strong>通知管理</strong><small><?= (int)$notificationActive ?> 条启用中</small></span>
        </a>
        <a class="quick-link" href="<?= e(url('admin/players.php')) ?>">
            <span class="quick-icon"><?= nav_icon('user') ?></span>
            <span><strong>玩家工具</strong><small>货币 / 密码 / 成绩</small></span>
        </a>
        <a class="quick-link" href="<?= e(url('admin/system.php')) ?>">
            <span class="quick-icon"><?= nav_icon('shield') ?></span>
            <span><strong>系统工具</strong><small>数据库 / 重算 Rating</small></span>
        </a>
        <a class="quick-link" href="<?= e(url('index.php')) ?>">
            <span class="quick-icon"><?= nav_icon('home') ?></span>
            <span><strong>返回控制台</strong><small>回到普通用户视图</small></span>
        </a>
    </div>
</section>

<?php page_end(); ?>
