<?php
declare(strict_types=1);

/**
 * 我的账号。
 */

require_once __DIR__ . '/../includes/bootstrap.php';
require_once __DIR__ . '/../includes/auth.php';
require_once __DIR__ . '/../includes/layout.php';
require_once __DIR__ . '/../includes/ranking.php';

$user = require_login();
$uid = (string)$user['id'];
$rank = user_rank($user);
$best = play_best($uid);
$recent = play_recent($uid, 10);
$playStats = play_stats($uid);
$progress = rating_frame_progress((float)$user['display_rating']);

page_start([
    'title'    => '我的账号',
    'heading'  => '我的账号',
    'eyebrow'  => 'ACCOUNT · PROFILE',
    'subtitle' => '查看你的账号资料、Rating 与最佳成绩。',
    'active'   => 'profile',
]);
?>

<section class="profile-hero">
    <div class="profile-hero-main">
        <?php render_user_avatar($user, 'avatar avatar-xl'); ?>
        <div class="profile-hero-copy">
            <span class="eyebrow">PLAYER PROFILE</span>
            <h2><?= e(user_display_name($user)) ?>
                <?php if (!empty($user['is_admin'])): ?><span class="mini-badge">ADMIN</span><?php endif; ?>
            </h2>
            <p><?= e((string)$user['email']) ?> · 注册于 <?= e(format_dt((string)$user['created_at'])) ?></p>
        </div>
    </div>
    <div class="profile-hero-side">
        <?php render_rating_plate((int)$user['rating'], 'lg'); ?>
        <div class="profile-rank-line">
            <span>当前名次</span>
            <?php render_rank_badge($rank, 'lg'); ?>
            <?php render_frame_chip($user['frame']); ?>
        </div>
    </div>
    <span class="profile-mark" aria-hidden="true">PR</span>
</section>

<div class="grid grid-2">
    <section class="card">
        <div class="card-head">
            <div><span class="eyebrow">ACCOUNT INFO</span><h3>账号资料</h3></div>
            <span class="pill is-ok">正常</span>
        </div>
        <div class="info-list">
            <div class="info-row"><span>UID</span><strong class="mono"><?= e(user_uid_label($user)) ?></strong></div>
            <div class="info-row"><span>用户名</span><strong><?= e($user['username'] !== '' ? user_display_name($user) : '尚未设置') ?></strong></div>
            <div class="info-row"><span>绑定邮箱</span><strong><?= e((string)$user['email']) ?></strong></div>
            <div class="info-row"><span>注册时间</span><strong><?= e(format_dt((string)$user['created_at'])) ?></strong></div>
            <div class="info-row"><span>AC</span><strong class="accent"><?= e(format_number((int)$user['eco']['ac'])) ?></strong></div>
            <div class="info-row"><span>DP</span><strong class="accent"><?= e(format_number((int)$user['eco']['dp'])) ?></strong></div>
            <div class="info-row"><span>NAVI</span><strong class="accent"><?= e(format_number((int)$user['eco']['navi'])) ?></strong></div>
        </div>
    </section>

    <section class="card">
        <div class="card-head">
            <div><span class="eyebrow">RATING TIER</span><h3>Rating 段位</h3></div>
            <?php render_frame_chip($user['frame']); ?>
        </div>
        <div class="frame-progress">
            <div class="frame-progress-top">
                <span class="frame-progress-current frame-text-<?= e($user['frame']['key']) ?>"><?= e(format_rating((int)$user['rating'])) ?></span>
                <?php if ($progress['next'] !== null): ?>
                    <span class="frame-progress-next">下一段位 <?= e(rating_frame_label($progress['next'])) ?></span>
                <?php else: ?>
                    <span class="frame-progress-next">已达最高段位</span>
                <?php endif; ?>
            </div>
            <div class="progress-track">
                <span class="progress-fill frame-<?= e($user['frame']['key']) ?>" style="--progress: <?= e(number_format($progress['progress'] * 100, 1, '.', '')) ?>%"></span>
            </div>
            <?php if ($progress['next'] !== null): ?>
                <p class="frame-progress-note">距离 <strong class="frame-text-<?= e($progress['next']['key']) ?>"><?= e(rating_frame_label($progress['next'])) ?></strong> 还需 <strong><?= e(number_format($progress['remaining'], 3, '.', '')) ?></strong>。</p>
            <?php else: ?>
                <p class="frame-progress-note">你已经站在服务器段位的顶端。</p>
            <?php endif; ?>
        </div>
        <div class="info-list compact">
            <div class="info-row"><span>服务器名次</span><strong><?= $rank !== null ? '#' . $rank : '暂未上榜' ?></strong></div>
            <div class="info-row"><span>游玩次数</span><strong><?= (int)$playStats['total_plays'] ?></strong></div>
            <div class="info-row"><span>游玩谱面</span><strong><?= (int)$playStats['total_charts'] ?></strong></div>
        </div>
    </section>
</div>

<section class="card">
    <div class="card-head">
        <div><span class="eyebrow">BEST PLAYS</span><h3>最佳成绩</h3></div>
        <span class="pill"><?= count($best) ?> 条</span>
    </div>
    <?php if ($best === []): ?>
        <?php render_empty_state('还没有成绩', '在游戏中游玩并上传成绩后，这里会显示你的最佳表现。', 'chart'); ?>
    <?php else: ?>
        <div class="table-wrap">
            <table class="table">
                <thead><tr><th>曲目</th><th>难度</th><th>定数</th><th>分数</th><th>单曲 Rating</th><th>时间</th></tr></thead>
                <tbody>
                <?php foreach (array_slice($best, 0, 20) as $play): ?>
                    <tr>
                        <td>
                            <span class="song-cell">
                                <span class="song-title"><?= e($play['chart']['title']) ?></span>
                                <span class="song-meta"><?= e($play['chart']['composer']) ?></span>
                            </span>
                        </td>
                        <td><span class="diff-badge diff-<?= e($play['chart']['difficulty']) ?>"><?= e($play['chart']['difficulty_label']) ?></span></td>
                        <td class="const-cell"><?= e(constant_label($play['chart']['constant'])) ?></td>
                        <td class="mono"><?= e($play['score_text']) ?></td>
                        <td><?= e($play['play_rating']) ?></td>
                        <td class="muted-cell"><?= e(format_date_value($play['created_at'])) ?></td>
                    </tr>
                <?php endforeach; ?>
                </tbody>
            </table>
        </div>
    <?php endif; ?>
</section>

<section class="card">
    <div class="card-head">
        <div><span class="eyebrow">RECENT PLAYS</span><h3>最近成绩</h3></div>
        <a class="text-link" href="<?= e(url('pages/rating-history.php')) ?>">Rating 曲线 <?= nav_icon('arrow') ?></a>
    </div>
    <?php if ($recent === []): ?>
        <?php render_empty_state('暂无最近成绩', '', 'clock'); ?>
    <?php else: ?>
        <div class="table-wrap">
            <table class="table table-compact">
                <thead><tr><th>曲目</th><th>难度</th><th>分数</th><th>单曲 Rating</th><th>时间</th></tr></thead>
                <tbody>
                <?php foreach ($recent as $play): ?>
                    <tr>
                        <td><?= e($play['chart']['title']) ?></td>
                        <td><span class="diff-badge diff-<?= e($play['chart']['difficulty']) ?>"><?= e($play['chart']['difficulty_label']) ?></span></td>
                        <td class="mono"><?= e($play['score_text']) ?></td>
                        <td><?= e($play['play_rating']) ?></td>
                        <td class="muted-cell"><?= e(format_dt($play['created_at'])) ?></td>
                    </tr>
                <?php endforeach; ?>
                </tbody>
            </table>
        </div>
    <?php endif; ?>
</section>

<?php page_end(); ?>
