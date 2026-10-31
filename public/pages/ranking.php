<?php
declare(strict_types=1);

/**
 * Rating 排行榜。
 */

require_once __DIR__ . '/../includes/bootstrap.php';
require_once __DIR__ . '/../includes/auth.php';
require_once __DIR__ . '/../includes/layout.php';
require_once __DIR__ . '/../includes/ranking.php';

$user = require_login();
$uid = (string)$user['id'];
$config = app_config();
$pageSize = max(1, (int)($config['ranking_page_size'] ?? 20));

$q = query_string('q');
$tier = query_string('tier', 'all');
if (rating_frame_by_key($tier) === null) {
    $tier = 'all';
}
$page = max(1, (int)query_string('page', '1'));

$stats = ranking_stats();
$total = ranking_count($q, $tier);
$totalPages = max(1, (int)ceil($total / $pageSize));
$page = min($page, $totalPages);
$offset = ($page - 1) * $pageSize;
$rows = ranking_fetch($pageSize, $offset, $q, $tier);
$myRank = user_rank($user);
$showPodium = $q === '' && $tier === 'all' && $page === 1;
$podium = $showPodium ? array_slice($rows, 0, 3) : [];

$pageUrl = static function (int $targetPage) use ($q, $tier): string {
    $params = ['page' => max(1, $targetPage)];
    if ($q !== '') {
        $params['q'] = $q;
    }
    if ($tier !== 'all') {
        $params['tier'] = $tier;
    }
    return url('pages/ranking.php?' . http_build_query($params));
};
$tierUrl = static function (string $key) use ($q): string {
    $params = [];
    if ($q !== '') {
        $params['q'] = $q;
    }
    if ($key !== 'all') {
        $params['tier'] = $key;
    }
    return url('pages/ranking.php' . ($params !== [] ? '?' . http_build_query($params) : ''));
};

page_start([
    'title'    => 'Rating 排行榜',
    'heading'  => 'Rating 排行榜',
    'eyebrow'  => 'RANKING · RATING',
    'subtitle' => '按总 Rating 从高到低排序，支持用户名搜索与段位筛选。',
    'active'   => 'ranking',
]);
?>

<section class="page-hero">
    <div class="page-hero-main">
        <span class="eyebrow">GLOBAL RATING RANKING</span>
        <h2>谁的旋律更接近极致</h2>
        <p>排行榜每页 <?= $pageSize ?> 人。点击玩家可以查看单独的公开档案与 Rating 曲线。</p>
    </div>
    <div class="page-hero-side">
        <span class="big-number"><?= $myRank !== null ? '#' . (int)$myRank : '—' ?></span>
        <span class="big-number-label">你的名次</span>
    </div>
    <span class="page-hero-mark" aria-hidden="true">PR</span>
</section>

<div class="stat-row stat-row-cards">
    <div class="stat-cell card"><span class="stat-label">参与排行</span><strong class="stat-number"><?= (int)$stats['ranked_total'] ?></strong></div>
    <div class="stat-cell card"><span class="stat-label">平均 Rating</span><strong class="stat-number"><?= e(format_rating((float)$stats['avg_rating'])) ?></strong></div>
    <div class="stat-cell card"><span class="stat-label">最高 Rating</span><strong class="stat-number accent"><?= e(format_rating((int)$stats['max_rating'])) ?></strong></div>
    <div class="stat-cell card"><span class="stat-label">你的 Rating</span><strong class="stat-number"><?= e(format_rating((int)$user['rating'])) ?></strong></div>
</div>

<?php if ($showPodium && $podium !== []): ?>
    <section class="podium" aria-label="排行榜前三名">
        <?php foreach ($podium as $player): ?>
            <a class="podium-card podium-<?= (int)$player['rank_no'] ?>"
               href="<?= e(url('pages/player.php?id=' . rawurlencode((string)$player['id']))) ?>">
                <span class="podium-label">TOP <?= (int)$player['rank_no'] ?></span>
                <?php render_user_avatar($player, 'avatar avatar-lg podium-avatar'); ?>
                <strong class="podium-name"><?= e(user_display_name($player)) ?></strong>
                <?php render_rating_plate((int)$player['rating'], 'md'); ?>
                <?php render_frame_chip($player['frame']); ?>
            </a>
        <?php endforeach; ?>
    </section>
<?php endif; ?>

<section class="card">
    <div class="card-head">
        <div><span class="eyebrow">ALL PLAYERS</span><h3>完整榜单</h3></div>
        <span class="pill"><?= (int)$total ?> 条结果</span>
    </div>

    <form class="filter-bar" method="get" action="<?= e(url('pages/ranking.php')) ?>">
        <label class="search-box">
            <?= nav_icon('search') ?>
            <input type="search" name="q" value="<?= e($q) ?>" placeholder="搜索用户名">
        </label>
        <select name="tier" class="select">
            <option value="all">全部段位</option>
            <?php foreach (rating_frames() as $frameOption): ?>
                <option value="<?= e($frameOption['key']) ?>" <?= $tier === $frameOption['key'] ? 'selected' : '' ?>>
                    <?= e(rating_frame_label($frameOption)) ?>
                </option>
            <?php endforeach; ?>
        </select>
        <button type="submit" class="btn btn-ghost">筛选</button>
        <?php if ($q !== '' || $tier !== 'all'): ?>
            <a class="btn btn-quiet" href="<?= e(url('pages/ranking.php')) ?>">重置</a>
        <?php endif; ?>
    </form>

    <div class="tier-chips">
        <a class="tier-chip <?= $tier === 'all' ? 'is-active' : '' ?>" href="<?= e($tierUrl('all')) ?>">
            全部 <span><?= (int)$stats['ranked_total'] ?></span>
        </a>
        <?php foreach ($stats['frames'] as $frameOption): ?>
            <a class="tier-chip frame-<?= e($frameOption['key']) ?> <?= $tier === $frameOption['key'] ? 'is-active' : '' ?>"
               href="<?= e($tierUrl($frameOption['key'])) ?>">
                <?= e(rating_frame_label($frameOption)) ?> <span><?= (int)$frameOption['count'] ?></span>
            </a>
        <?php endforeach; ?>
    </div>

    <?php if ($rows === []): ?>
        <?php render_empty_state(
            $q !== '' || $tier !== 'all' ? '没有匹配的玩家' : '榜单还是空的',
            $q !== '' || $tier !== 'all' ? '换一个关键词或段位再试试。' : '等第一位玩家上传成绩后，这里就会亮起来。',
            'trophy'
        ); ?>
    <?php else: ?>
        <div class="table-wrap">
            <table class="table">
                <thead>
                <tr><th>名次</th><th>玩家</th><th>Rating</th><th>段位</th><th>注册时间</th><th>状态</th></tr>
                </thead>
                <tbody>
                <?php foreach ($rows as $player): ?>
                    <?php $isMe = (string)$player['id'] === $uid; ?>
                    <tr class="<?= $isMe ? 'is-me' : '' ?>">
                        <td><?php render_rank_badge((int)$player['rank_no'], 'sm'); ?></td>
                        <td>
                            <span class="player-cell">
                                <?php render_user_avatar($player, 'avatar avatar-xs'); ?>
                                <a class="player-name" href="<?= e(url('pages/player.php?id=' . rawurlencode((string)$player['id']))) ?>">
                                    <?= e(user_display_name($player)) ?>
                                </a>
                                <?php if ($isMe): ?><span class="mini-badge is-muted">你</span><?php endif; ?>
                                <?php if (!empty($player['is_admin'])): ?><span class="mini-badge">ADMIN</span><?php endif; ?>
                            </span>
                        </td>
                        <td><?php render_rating_plate((int)$player['rating'], 'sm'); ?></td>
                        <td><?php render_frame_chip($player['frame']); ?></td>
                        <td class="muted-cell"><?= e(format_date_value((string)$player['created_at'])) ?></td>
                        <td>
                            <?php if (!empty($player['is_banned'])): ?>
                                <span class="status-dot is-banned">已封禁</span>
                            <?php else: ?>
                                <span class="status-dot is-ok">正常</span>
                            <?php endif; ?>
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
