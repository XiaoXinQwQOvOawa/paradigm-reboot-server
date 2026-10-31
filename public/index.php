<?php
declare(strict_types=1);

/**
 * 控制台首页。
 */

require_once __DIR__ . '/includes/bootstrap.php';
require_once __DIR__ . '/includes/auth.php';
require_once __DIR__ . '/includes/layout.php';
require_once __DIR__ . '/includes/ranking.php';

$user = require_login();
$uid = (string)$user['id'];
$rank = user_rank($user);
$stats = ranking_stats();
$topPlayers = ranking_fetch(5, 0);
$playStats = play_stats($uid);
rating_history_ensure($user);

$hour = (int)date('G');
$greeting = $hour < 5 ? '夜深了' : ($hour < 11 ? '早上好' : ($hour < 18 ? '下午好' : '晚上好'));
$weekdays = ['日', '一', '二', '三', '四', '五', '六'];
$today = date('Y 年 n 月 j 日') . ' · 星期' . $weekdays[(int)date('w')];

page_start([
    'title'    => '控制台',
    'heading'  => '控制台',
    'eyebrow'  => 'DASHBOARD',
    'subtitle' => $today,
    'active'   => 'home',
]);
?>

<section class="hero-card">
    <div class="hero-copy">
        <span class="eyebrow">WELCOME BACK</span>
        <h2><?= e($greeting) ?>，<?= e(user_display_name($user)) ?>。</h2>
        <p>这里记录着你在 Paradigm Reboot Server 中的每一步。查看排行榜、回顾 Rating 轨迹，或者为下一次突破做好准备。</p>
        <div class="hero-actions">
            <a class="btn btn-primary" href="<?= e(url('pages/ranking.php')) ?>">
                <?= nav_icon('trophy') ?><span>Rating 排行榜</span>
            </a>
            <a class="btn btn-ghost" href="<?= e(url('pages/profile.php')) ?>">
                <?= nav_icon('user') ?><span>我的账号</span>
            </a>
        </div>
    </div>
    <div class="hero-identity">
        <?php render_user_avatar($user, 'avatar avatar-xl'); ?>
        <div class="hero-name"><?= e(user_display_name($user)) ?></div>
        <?php render_rating_plate((int)$user['rating'], 'lg'); ?>
        <div class="hero-rank">
            <span class="hero-rank-label">当前名次</span>
            <?php render_rank_badge($rank); ?>
        </div>
        <div class="hero-frame-label"><?= e(rating_frame_label($user['frame'])) ?></div>
    </div>
    <span class="hero-mark" aria-hidden="true">PR</span>
</section>

<div class="grid grid-2">
    <section class="card">
        <div class="card-head">
            <div><span class="eyebrow">ACCOUNT</span><h3>账号概览</h3></div>
            <a class="text-link" href="<?= e(url('pages/profile.php')) ?>">详情 <?= nav_icon('arrow') ?></a>
        </div>
        <div class="info-list">
            <div class="info-row"><span>UID</span><strong class="mono"><?= e(user_uid_label($user)) ?></strong></div>
            <div class="info-row"><span>用户名</span><strong><?= e($user['username'] !== '' ? user_display_name($user) : '尚未设置') ?></strong></div>
            <div class="info-row"><span>绑定邮箱</span><strong><?= e((string)$user['email']) ?></strong></div>
            <div class="info-row"><span>注册时间</span><strong><?= e(format_dt((string)$user['created_at'])) ?></strong></div>
            <div class="info-row"><span>AC / DP</span><strong class="accent"><?= e(format_number((int)$user['eco']['ac'])) ?> / <?= e(format_number((int)$user['eco']['dp'])) ?></strong></div>
        </div>
        <div class="card-foot-links">
            <a class="chip-link" href="<?= e(url('pages/settings.php')) ?>"><?= nav_icon('gem') ?>用户设置</a>
            <a class="chip-link" href="<?= e(url('pages/rating-history.php')) ?>"><?= nav_icon('wave') ?>Rating 记录</a>
        </div>
    </section>

    <section class="card">
        <div class="card-head">
            <div><span class="eyebrow">SERVER</span><h3>服务器概况</h3></div>
            <span class="pill"><?= (int)$stats['players_total'] ?> 位玩家</span>
        </div>
        <div class="stat-row">
            <div class="stat-cell"><span class="stat-label">参与排行</span><strong class="stat-number"><?= (int)$stats['ranked_total'] ?></strong></div>
            <div class="stat-cell"><span class="stat-label">平均 Rating</span><strong class="stat-number"><?= e(format_rating((float)$stats['avg_rating'])) ?></strong></div>
            <div class="stat-cell"><span class="stat-label">最高 Rating</span><strong class="stat-number accent"><?= e(format_rating((int)$stats['max_rating'])) ?></strong></div>
        </div>
        <div class="frame-bars">
            <?php
            $frameMax = 1;
            foreach ($stats['frames'] as $frameItem) {
                $frameMax = max($frameMax, (int)$frameItem['count']);
            }
            foreach ($stats['frames'] as $frameItem):
                $width = max(2, (int)round(((int)$frameItem['count'] / $frameMax) * 100));
                ?>
                <div class="frame-bar-row">
                    <span class="frame-bar-label frame-text-<?= e($frameItem['key']) ?>"><?= e(rating_frame_label($frameItem)) ?></span>
                    <span class="frame-bar-track"><span class="frame-bar-fill frame-<?= e($frameItem['key']) ?>" style="--bar-width: <?= $width ?>%"></span></span>
                    <span class="frame-bar-count"><?= (int)$frameItem['count'] ?></span>
                </div>
            <?php endforeach; ?>
        </div>
        <div class="delta-note is-up">
            你的游玩成绩：<?= (int)$playStats['total_plays'] ?> 次 · <?= (int)$playStats['total_charts'] ?> 张谱面
        </div>
    </section>
</div>

<div class="grid grid-2">
    <section class="card">
        <div class="card-head">
            <div><span class="eyebrow">TOP RANK</span><h3>Rating 前五</h3></div>
            <a class="text-link" href="<?= e(url('pages/ranking.php')) ?>">完整榜单 <?= nav_icon('arrow') ?></a>
        </div>
        <?php if ($topPlayers === []): ?>
            <?php render_empty_state('榜单还是空的', '等第一位玩家上传成绩后，这里就会亮起来。', 'trophy'); ?>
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

    <section class="card quick-card">
        <div class="card-head">
            <div><span class="eyebrow">SHORTCUTS</span><h3>快捷入口</h3></div>
        </div>
        <div class="quick-grid">
            <a class="quick-link" href="<?= e(url('pages/ranking.php')) ?>">
                <span class="quick-icon"><?= nav_icon('trophy') ?></span>
                <span><strong>Rating 排行榜</strong><small>按总 Rating 排序</small></span>
            </a>
            <a class="quick-link" href="<?= e(url('pages/songs-ranking.php')) ?>">
                <span class="quick-icon"><?= nav_icon('chart') ?></span>
                <span><strong>单曲 Rating 榜</strong><small>全服最高单曲成绩</small></span>
            </a>
            <a class="quick-link" href="<?= e(url('pages/rating-history.php')) ?>">
                <span class="quick-icon"><?= nav_icon('wave') ?></span>
                <span><strong>Rating 记录</strong><small>查看变化曲线</small></span>
            </a>
            <a class="quick-link" href="<?= e(url('pages/settings.php')) ?>">
                <span class="quick-icon"><?= nav_icon('gem') ?></span>
                <span><strong>用户设置</strong><small>用户名 / 密码 / 头像</small></span>
            </a>
        </div>
    </section>
</div>

<?php page_end(); ?>
