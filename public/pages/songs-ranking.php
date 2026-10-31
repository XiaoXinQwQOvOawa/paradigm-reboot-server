<?php
declare(strict_types=1);

/**
 * 单曲 Rating 榜：全服最高单曲成绩。
 */

require_once __DIR__ . '/../includes/bootstrap.php';
require_once __DIR__ . '/../includes/auth.php';
require_once __DIR__ . '/../includes/layout.php';
require_once __DIR__ . '/../includes/ranking.php';

$user = require_login();
$config = app_config();
$pageSize = max(1, (int)($config['songs_page_size'] ?? 25));

$q = query_string('q');
$page = max(1, (int)query_string('page', '1'));
$total = top_plays_count($q);
$totalPages = max(1, (int)ceil($total / $pageSize));
$page = min($page, $totalPages);
$offset = ($page - 1) * $pageSize;
$rows = top_plays_fetch($pageSize, $offset, $q);

$pageUrl = static function (int $targetPage) use ($q): string {
    $params = ['page' => max(1, $targetPage)];
    if ($q !== '') {
        $params['q'] = $q;
    }
    return url('pages/songs-ranking.php?' . http_build_query($params));
};

page_start([
    'title'    => '单曲 Rating 榜',
    'heading'  => '单曲 Rating 榜',
    'eyebrow'  => 'RANKING · CHARTS',
    'subtitle' => '全服最高单曲成绩，按单曲 Rating 排序。',
    'active'   => 'songs',
]);
?>

<section class="page-hero">
    <div class="page-hero-main">
        <span class="eyebrow">BEST SINGLE PLAYS</span>
        <h2>单曲成绩的天花板</h2>
        <p>这里统计每个玩家在每个谱面上的最高分，按服务器计算出的单曲 Rating 排序。</p>
    </div>
    <div class="page-hero-side">
        <span class="big-number"><?= (int)$total ?></span>
        <span class="big-number-label">条成绩</span>
    </div>
    <span class="page-hero-mark" aria-hidden="true">PR</span>
</section>

<section class="card">
    <div class="card-head">
        <div><span class="eyebrow">TOP PLAYS</span><h3>成绩列表</h3></div>
        <span class="pill">按单曲 Rating</span>
    </div>

    <form class="filter-bar" method="get" action="<?= e(url('pages/songs-ranking.php')) ?>">
        <label class="search-box">
            <?= nav_icon('search') ?>
            <input type="search" name="q" value="<?= e($q) ?>" placeholder="搜索玩家用户名">
        </label>
        <button type="submit" class="btn btn-ghost">搜索</button>
        <?php if ($q !== ''): ?>
            <a class="btn btn-quiet" href="<?= e(url('pages/songs-ranking.php')) ?>">重置</a>
        <?php endif; ?>
    </form>

    <?php if ($rows === []): ?>
        <?php render_empty_state('还没有成绩', $q !== '' ? '换个用户名再试试。' : '等玩家上传成绩后，这里就会亮起来。', 'chart'); ?>
    <?php else: ?>
        <div class="table-wrap">
            <table class="table">
                <thead>
                <tr><th>#</th><th>曲目</th><th>难度</th><th>定数</th><th>分数</th><th>单曲 Rating</th><th>玩家</th><th>时间</th></tr>
                </thead>
                <tbody>
                <?php foreach ($rows as $index => $row): ?>
                    <?php $play = $row['play']; $player = $row['user']; ?>
                    <tr>
                        <td class="mono"><?= $offset + $index + 1 ?></td>
                        <td>
                            <span class="song-cell">
                                <span class="song-title"><?= e($play['chart']['title']) ?></span>
                                <span class="song-meta"><?= e($play['chart']['composer']) ?></span>
                            </span>
                        </td>
                        <td><span class="diff-badge diff-<?= e($play['chart']['difficulty']) ?>"><?= e($play['chart']['difficulty_label']) ?></span></td>
                        <td class="const-cell"><?= e(constant_label($play['chart']['constant'])) ?></td>
                        <td class="mono"><?= e($play['score_text']) ?></td>
                        <td class="accent"><?= e($play['play_rating']) ?></td>
                        <td>
                            <span class="player-cell">
                                <?php render_user_avatar($player, 'avatar avatar-xs'); ?>
                                <a class="player-name" href="<?= e(url('pages/player.php?id=' . rawurlencode((string)$player['id']))) ?>">
                                    <?= e(user_display_name($player)) ?>
                                </a>
                            </span>
                        </td>
                        <td class="muted-cell"><?= e(format_date_value($play['created_at'])) ?></td>
                    </tr>
                <?php endforeach; ?>
                </tbody>
            </table>
        </div>

        <?php render_pagination($page, $totalPages, $pageUrl); ?>
    <?php endif; ?>
</section>

<?php page_end(); ?>
