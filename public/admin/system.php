<?php
declare(strict_types=1);

/**
 * 管理后台 · 系统工具。
 */

require_once __DIR__ . '/../includes/bootstrap.php';
require_once __DIR__ . '/../includes/auth.php';
require_once __DIR__ . '/../includes/admin.php';
require_once __DIR__ . '/../includes/layout.php';

$me = require_admin();

if ($_SERVER['REQUEST_METHOD'] === 'POST') {
    if (!csrf_check()) {
        flash_set('error', '会话已过期，请刷新页面后重试');
        redirect(url('admin/system.php'));
    }
    if (post_string('action') === 'recalc_all') {
        $count = admin_recalculate_all();
        if ($count < 0) {
            flash_set('error', '歌曲数据不可用，请检查 public/config.php 的 game_data_dir（songs.json）');
        } else {
            flash_set('success', '已重新计算 ' . $count . ' 位玩家的 Rating');
        }
    } else {
        flash_set('error', '未知操作');
    }
    redirect(url('admin/system.php'));
}

$counts = admin_system_counts();
$stats = admin_stats();
$songs = load_songs();
$config = app_config();
$mysqlVersion = '—';
try {
    $mysqlVersion = (string)app_db()->query('SELECT VERSION()')->fetchColumn();
} catch (Throwable $error) {
}

page_start([
    'title'    => '系统工具',
    'heading'  => '系统工具',
    'eyebrow'  => 'ADMIN · SYSTEM',
    'subtitle' => '数据库概况、站点配置与 Rating 重算。',
    'active'   => 'admin',
]);
?>

<section class="page-hero">
    <div class="page-hero-main">
        <span class="eyebrow">SYSTEM</span>
        <h2>服务器与站点状态</h2>
        <p>这里展示数据库表数量、游戏数据与网站配置。Rating 重算会遍历所有玩家的成绩。</p>
    </div>
    <div class="page-hero-side">
        <span class="big-number"><?= (int)($counts['users'] ?? 0) ?></span>
        <span class="big-number-label">注册用户</span>
    </div>
    <span class="page-hero-mark" aria-hidden="true">PR</span>
</section>

<?php render_admin_tabs('system'); ?>

<div class="grid grid-2">
    <section class="card">
        <div class="card-head"><div><span class="eyebrow">DATABASE</span><h3>数据表</h3></div><span class="pill">MySQL <?= e($mysqlVersion) ?></span></div>
        <div class="info-list">
            <?php foreach ($counts as $table => $count): ?>
                <div class="info-row"><span class="mono"><?= e($table) ?></span><strong><?= (int)$count ?></strong></div>
            <?php endforeach; ?>
        </div>
    </section>

    <section class="card">
        <div class="card-head"><div><span class="eyebrow">CONFIG</span><h3>站点配置</h3></div></div>
        <div class="info-list">
            <div class="info-row"><span>站点名称</span><strong><?= e((string)($config['site_name'] ?? '')) ?></strong></div>
            <div class="info-row"><span>站点地址</span><strong class="mono-break"><?= e((string)($config['site_url'] ?? '') !== '' ? (string)$config['site_url'] : '自动推断') ?></strong></div>
            <div class="info-row"><span>邀请码</span><strong><?= !empty($config['invite_required']) ? '开启' : '关闭' ?></strong></div>
            <div class="info-row"><span>Resend 邮件</span><strong><?= (!empty($config['resend']['enabled']) && trim((string)($config['resend']['api_key'] ?? '')) !== '') ? '已配置' : '未配置' ?></strong></div>
            <div class="info-row"><span>Turnstile</span><strong><?= (!empty($config['turnstile']['enabled']) && trim((string)($config['turnstile']['site_key'] ?? '')) !== '') ? '开启' : '关闭' ?></strong></div>
            <div class="info-row"><span>游戏数据目录</span><strong class="mono-break"><?= e((string)($config['game_data_dir'] ?? '')) ?></strong></div>
            <div class="info-row"><span>曲目数量</span><strong><?= count($songs) ?></strong></div>
            <div class="info-row"><span>PHP</span><strong><?= e(PHP_VERSION) ?></strong></div>
            <div class="info-row"><span>玩家最高 Rating</span><strong><?= e(format_rating((int)$stats['max_rating'])) ?></strong></div>
        </div>
    </section>
</div>

<section class="card">
    <div class="card-head">
        <div><span class="eyebrow">MAINTENANCE</span><h3>重新计算全部 Rating</h3></div>
        <?= nav_icon('shield') ?>
    </div>
    <p class="form-hint">按当前歌曲定数与每个谱面的最高成绩重算所有玩家的 Rating，并在数值变化时写入 rating_history。玩家数量较多时可能需要几十秒。</p>
    <form method="post" action="<?= e(url('admin/system.php')) ?>" class="form">
        <input type="hidden" name="_csrf" value="<?= e(csrf_token()) ?>">
        <input type="hidden" name="action" value="recalc_all">
        <div class="form-actions">
            <button type="submit" class="btn btn-primary" onclick="return confirm('确认重新计算全部玩家的 Rating？')">开始重算</button>
        </div>
    </form>
</section>

<section class="card card-muted">
    <div class="card-head"><div><span class="eyebrow">NOTES</span><h3>部署提示</h3></div></div>
    <ul class="note-list">
        <li><span class="note-dot"></span>网站直接连接游戏服务器的 MySQL，请确保 public/config.php 与 .env 的数据库配置一致。</li>
        <li><span class="note-dot"></span>游戏内注册已关闭时，新用户只能通过网站邀请码注册。</li>
        <li><span class="note-dot"></span>修改用户密码后，游戏端已签发的 JWT 仍然有效，直到过期。</li>
        <li><span class="note-dot"></span>rating_history 由 Node 游戏服务器在 Rating 变化时写入；本页重算也会补写变化记录。</li>
    </ul>
</section>

<?php page_end(); ?>
