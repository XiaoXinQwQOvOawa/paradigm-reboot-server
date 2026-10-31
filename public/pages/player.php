<?php
declare(strict_types=1);

/**
 * 玩家公开档案。
 */

require_once __DIR__ . '/../includes/bootstrap.php';
require_once __DIR__ . '/../includes/auth.php';
require_once __DIR__ . '/../includes/layout.php';
require_once __DIR__ . '/../includes/ranking.php';

$me = require_login();
$playerId = query_string('id');
$player = $playerId !== '' ? user_find_by_id($playerId) : null;

if ($player === null) {
    http_response_code(404);
    page_start([
        'title'    => '玩家不存在',
        'heading'  => '玩家档案',
        'eyebrow'  => 'PLAYER · NOT FOUND',
        'subtitle' => '没有找到这个玩家。',
        'active'   => 'ranking',
    ]);
    render_empty_state('玩家不存在', '这个玩家可能已被删除，或者链接有误。', 'user');
    echo '<div class="page-actions"><a class="btn btn-ghost" href="' . e(url('pages/ranking.php')) . '">返回排行榜</a></div>';
    page_end();
    exit;
}

$player = ranking_attach_user_meta([$player])[0];
rating_history_ensure($player);

$rank = user_rank($player);
$best = play_best((string)$player['id']);
$recent = play_recent((string)$player['id'], 10);
$playStats = play_stats((string)$player['id']);
$history = rating_history_load((string)$player['id']);
$historyJson = json_encode($history, JSON_HEX_TAG | JSON_HEX_AMP | JSON_HEX_APOS | JSON_HEX_QUOT | JSON_UNESCAPED_SLASHES);
if ($historyJson === false) {
    $historyJson = '[]';
}
$isMe = (string)$player['id'] === (string)$me['id'];
$progress = rating_frame_progress((float)$player['display_rating']);

page_start([
    'title'    => user_display_name($player) . ' 的档案',
    'heading'  => '玩家档案',
    'eyebrow'  => 'PLAYER · ' . ($rank !== null ? '#' . $rank : '—'),
    'subtitle' => '来自排行榜的公开资料。',
    'active'   => 'ranking',
]);
?>

<section class="profile-hero">
    <div class="profile-hero-main">
        <?php render_user_avatar($player, 'avatar avatar-xl'); ?>
        <div class="profile-hero-copy">
            <span class="eyebrow">PLAYER PROFILE</span>
            <h2><?= e(user_display_name($player)) ?>
                <?php if ($isMe): ?><span class="mini-badge is-muted">你</span><?php endif; ?>
                <?php if (!empty($player['is_admin'])): ?><span class="mini-badge">ADMIN</span><?php endif; ?>
                <?php if (!empty($player['is_banned'])): ?><span class="mini-badge is-warn">已封禁</span><?php endif; ?>
            </h2>
            <p>UID <?= e(user_uid_label($player)) ?> · 注册于 <?= e(format_dt((string)$player['created_at'])) ?></p>
            <div class="profile-hero-links">
                <a class="text-link" href="<?= e(url('pages/ranking.php')) ?>"><?= nav_icon('arrow') ?> 返回排行榜</a>
                <a class="text-link" href="<?= e(url('pages/songs-ranking.php')) ?>"><?= nav_icon('chart') ?> 单曲榜</a>
            </div>
        </div>
    </div>
    <div class="profile-hero-side">
        <?php render_rating_plate((int)$player['rating'], 'lg'); ?>
        <div class="profile-rank-line">
            <span>名次</span>
            <?php render_rank_badge($rank, 'lg'); ?>
            <?php render_frame_chip($player['frame']); ?>
        </div>
    </div>
    <span class="profile-mark" aria-hidden="true">PR</span>
</section>

<div class="grid grid-2">
    <section class="card">
        <div class="card-head">
            <div><span class="eyebrow">RATING TIER</span><h3>Rating 段位</h3></div>
            <?php render_frame_chip($player['frame']); ?>
        </div>
        <div class="frame-progress">
            <div class="frame-progress-top">
                <span class="frame-progress-current frame-text-<?= e($player['frame']['key']) ?>"><?= e(format_rating((int)$player['rating'])) ?></span>
                <?php if ($progress['next'] !== null): ?>
                    <span class="frame-progress-next">下一段位 <?= e(rating_frame_label($progress['next'])) ?></span>
                <?php else: ?>
                    <span class="frame-progress-next">已达最高段位</span>
                <?php endif; ?>
            </div>
            <div class="progress-track">
                <span class="progress-fill frame-<?= e($player['frame']['key']) ?>" style="--progress: <?= e(number_format($progress['progress'] * 100, 1, '.', '')) ?>%"></span>
            </div>
            <?php if ($progress['next'] !== null): ?>
                <p class="frame-progress-note">距离 <strong class="frame-text-<?= e($progress['next']['key']) ?>"><?= e(rating_frame_label($progress['next'])) ?></strong> 还需 <strong><?= e(number_format($progress['remaining'], 3, '.', '')) ?></strong>。</p>
            <?php endif; ?>
        </div>
    </section>

    <section class="card">
        <div class="card-head">
            <div><span class="eyebrow">STATUS</span><h3>账号状态</h3></div>
            <span class="pill <?= !empty($player['is_banned']) ? 'is-warn' : 'is-ok' ?>"><?= !empty($player['is_banned']) ? '已封禁' : '正常' ?></span>
        </div>
        <div class="info-list">
            <div class="info-row"><span>UID</span><strong class="mono"><?= e(user_uid_label($player)) ?></strong></div>
            <div class="info-row"><span>服务器名次</span><strong><?= $rank !== null ? '#' . $rank : '未上榜' ?></strong></div>
            <div class="info-row"><span>段位</span><strong class="frame-text-<?= e($player['frame']['key']) ?>"><?= e(rating_frame_label($player['frame'])) ?></strong></div>
            <div class="info-row"><span>注册时间</span><strong><?= e(format_dt((string)$player['created_at'])) ?></strong></div>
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
        <?php render_empty_state('还没有成绩', '', 'chart'); ?>
    <?php else: ?>
        <div class="table-wrap">
            <table class="table">
                <thead><tr><th>曲目</th><th>难度</th><th>定数</th><th>分数</th><th>单曲 Rating</th></tr></thead>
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
                    </tr>
                <?php endforeach; ?>
                </tbody>
            </table>
        </div>
    <?php endif; ?>
</section>

<?php if ($recent !== []): ?>
<section class="card">
    <div class="card-head">
        <div><span class="eyebrow">RECENT PLAYS</span><h3>最近成绩</h3></div>
    </div>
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
</section>
<?php endif; ?>

<section class="chart-card">
    <div class="chart-head">
        <div>
            <span class="eyebrow">RATING CURVE</span>
            <div class="chart-title"><?= e(user_display_name($player)) ?> 的 Rating 变化</div>
            <div class="chart-sub" id="ptt-chart-sub">上传成绩时自动记录</div>
        </div>
        <div class="chart-tabs" id="ptt-range-tabs" hidden>
            <button type="button" data-ptt-range="7">7 天</button>
            <button type="button" data-ptt-range="30">30 天</button>
            <button type="button" data-ptt-range="90">90 天</button>
            <button type="button" data-ptt-range="all" class="active">全部</button>
        </div>
    </div>
    <div class="ptt-chart" id="ptt-chart">
        <div class="chart-empty">加载中…</div>
    </div>
</section>

<script type="application/json" id="ptt-history-data"><?= $historyJson ?></script>

<div class="page-actions">
    <a class="btn btn-ghost" href="<?= e(url('pages/ranking.php')) ?>">返回 Rating 排行榜</a>
    <a class="btn btn-ghost" href="<?= e(url('pages/songs-ranking.php')) ?>">浏览单曲榜</a>
</div>

<?php page_end(['assets/rating-chart.js']); ?>
