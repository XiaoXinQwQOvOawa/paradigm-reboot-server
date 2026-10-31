<?php
declare(strict_types=1);

/**
 * Rating 变化记录。
 */

require_once __DIR__ . '/../includes/bootstrap.php';
require_once __DIR__ . '/../includes/auth.php';
require_once __DIR__ . '/../includes/layout.php';
require_once __DIR__ . '/../includes/ranking.php';

$user = require_login();
$uid = (string)$user['id'];
rating_history_ensure($user);
$history = rating_history_load($uid);

$values = array_map(static fn(array $point): float => (float)$point[1], $history);
$recordCount = count($history);
$historyMax = $values !== [] ? max($values) : null;
$historyMin = $values !== [] ? min($values) : null;
$lastDelta = $recordCount >= 2 ? $values[$recordCount - 1] - $values[$recordCount - 2] : null;
$historyJson = json_encode($history, JSON_HEX_TAG | JSON_HEX_AMP | JSON_HEX_APOS | JSON_HEX_QUOT | JSON_UNESCAPED_SLASHES);
if ($historyJson === false) {
    $historyJson = '[]';
}

page_start([
    'title'    => 'Rating 记录',
    'heading'  => 'Rating 记录',
    'eyebrow'  => 'ACCOUNT · RATING LOG',
    'subtitle' => '每次上传成绩后，服务器会记录 Rating 变化。',
    'active'   => 'history',
]);
?>

<section class="page-hero">
    <div class="page-hero-main">
        <span class="eyebrow">RATING HISTORY</span>
        <h2>你的推分轨迹</h2>
        <p>折线数据来自服务器写入的 rating_history。切换时间范围，看看最近一段时间的走势。</p>
    </div>
    <div class="page-hero-side">
        <?php render_rating_plate((int)$user['rating'], 'lg'); ?>
        <?php if ($lastDelta !== null): ?>
            <span class="delta-badge <?= $lastDelta >= 0 ? 'is-up' : 'is-down' ?>">
                最近 <?= $lastDelta >= 0 ? '+' : '' ?><?= e(number_format($lastDelta, 3, '.', '')) ?>
            </span>
        <?php endif; ?>
    </div>
    <span class="page-hero-mark" aria-hidden="true">PR</span>
</section>

<div class="stat-row stat-row-cards">
    <div class="stat-cell card">
        <span class="stat-label">历史最高</span>
        <strong class="stat-number"><?= $historyMax !== null ? e(number_format($historyMax, 3, '.', '')) : '—' ?></strong>
    </div>
    <div class="stat-cell card">
        <span class="stat-label">历史最低</span>
        <strong class="stat-number"><?= $historyMin !== null ? e(number_format($historyMin, 3, '.', '')) : '—' ?></strong>
    </div>
    <div class="stat-cell card">
        <span class="stat-label">记录条数</span>
        <strong class="stat-number"><?= $recordCount ?></strong>
    </div>
    <div class="stat-cell card">
        <span class="stat-label">记录跨度</span>
        <strong class="stat-number stat-number-sm">
            <?php if ($history !== []): ?>
                <?= e(format_date_value($history[0][0] / 1000)) ?> → <?= e(format_date_value($history[$recordCount - 1][0] / 1000)) ?>
            <?php else: ?>
                —
            <?php endif; ?>
        </strong>
    </div>
</div>

<section class="chart-card">
    <div class="chart-head">
        <div>
            <span class="eyebrow">CURVE</span>
            <div class="chart-title">Rating 变化</div>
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

<section class="card card-muted">
    <div class="card-head">
        <div><span class="eyebrow">ABOUT</span><h3>关于 Rating 记录</h3></div>
    </div>
    <ul class="note-list">
        <li><span class="note-dot"></span>只有 Rating 数值发生变化时才会写入一条记录。</li>
        <li><span class="note-dot"></span>历史数据从本次更新后开始积累；旧成绩不会补写历史。</li>
        <li><span class="note-dot"></span>Rating 由每个谱面的最高成绩计算，取 15 首最新赛季 + 35 首其它谱面。</li>
    </ul>
</section>

<script type="application/json" id="ptt-history-data"><?= $historyJson ?></script>

<?php page_end(['assets/rating-chart.js']); ?>
