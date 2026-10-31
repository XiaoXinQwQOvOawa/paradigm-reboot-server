<?php
declare(strict_types=1);

/**
 * 全站布局与展示辅助。
 */

require_once __DIR__ . '/bootstrap.php';
require_once __DIR__ . '/auth.php';
require_once __DIR__ . '/ranking.php';
require_once __DIR__ . '/notification.php';
require_once __DIR__ . '/turnstile.php';

function nav_icon(string $name): string
{
    $icons = [
        'home' => '<path d="M4 11.2 12 4l8 7.2"/><path d="M6.5 9.8V20h11V9.8"/><path d="M9.8 20v-5.4h4.4V20"/>',
        'user' => '<circle cx="12" cy="8" r="3.4"/><path d="M5.5 20c.6-3.6 3.1-5.6 6.5-5.6s5.9 2 6.5 5.6"/>',
        'wave' => '<path d="M3.5 14.5h3.2l2.1-6 3.1 10 2.4-7.4 1.6 3.4h4.6"/>',
        'gem'  => '<path d="m12 3.8 6.4 4.1L20 14.6 12 20l-8-5.4 1.6-6.7L12 3.8Z"/><path d="m4.4 8.5 7.6 3.1 7.6-3.1"/><path d="M12 11.6V20"/>',
        'trophy' => '<path d="M8 4.5h8v4.2a4 4 0 0 1-8 0V4.5Z"/><path d="M8 5.6H4.8v1.6A3.1 3.1 0 0 0 8 10.3"/><path d="M16 5.6h3.2v1.6a3.1 3.1 0 0 1-3.2 3.1"/><path d="M12 12.8V17"/><path d="M8.5 20h7"/><path d="M10 17h4l.8 3h-5.6l.8-3Z"/>',
        'frame' => '<rect x="4.5" y="4.5" width="15" height="15" rx="4"/><rect x="8" y="8" width="8" height="8" rx="2"/><path d="M4.5 9.5h2M17.5 14.5h2M9.5 4.5v2M14.5 17.5v2"/>',
        'shield' => '<path d="M12 3.6 19 6v5.2c0 4.4-3 7.2-7 9.2-4-2-7-4.8-7-9.2V6l7-2.4Z"/><path d="m8.8 12.1 2.2 2.2 4.3-4.4"/>',
        'logout' => '<path d="M14.5 8.2V5.6H5.8v12.8h8.7v-2.6"/><path d="M10.8 12h8.6"/><path d="m16.6 8.7 3.4 3.3-3.4 3.3"/>',
        'menu' => '<path d="M4 7h16M4 12h16M4 17h16"/>',
        'search' => '<circle cx="10.8" cy="10.8" r="5.6"/><path d="m15.2 15.2 4.2 4.2"/>',
        'copy' => '<rect x="8.5" y="8.5" width="10" height="10" rx="2"/><path d="M15.5 8.5v-2a2 2 0 0 0-2-2h-6a2 2 0 0 0-2 2v6a2 2 0 0 0 2 2h2"/>',
        'arrow' => '<path d="M5 12h14"/><path d="m14 7 5 5-5 5"/>',
        'spark' => '<path d="m12 3 1.7 5.3L19 10l-5.3 1.7L12 17l-1.7-5.3L5 10l5.3-1.7L12 3Z"/><path d="m18.5 15.5.8 2.2 2.2.8-2.2.8-.8 2.2-.8-2.2-2.2-.8 2.2-.8.8-2.2Z"/>',
        'chart' => '<path d="M4 19.5V13M9.3 19.5V7.5M14.7 19.5v-9M20 19.5V4.5"/>',
        'users' => '<circle cx="9" cy="8.2" r="3"/><path d="M3.8 19c.5-3.2 2.6-5 5.2-5s4.7 1.8 5.2 5"/><path d="M15.2 5.7a2.8 2.8 0 0 1 0 5.4"/><path d="M16.6 14.2c2 .4 3.3 2.1 3.6 4.8"/>',
        'ticket' => '<path d="M4 7.5h16v3a2 2 0 0 0 0 4v3H4v-3a2 2 0 0 0 0-4v-3Z"/><path d="M9 7.5v10" stroke-dasharray="2 2.4"/>',
        'clock' => '<circle cx="12" cy="12" r="8.2"/><path d="M12 7.5V12l3 1.8"/>',
        'bell' => '<path d="M6.5 9.8a5.5 5.5 0 0 1 11 0c0 4.2 1.4 5.6 2.2 6.4H4.3c.8-.8 2.2-2.2 2.2-6.4Z"/><path d="M9.8 19a2.4 2.4 0 0 0 4.4 0"/>',
        'megaphone' => '<path d="M4.5 10.2v3.6l11 5V5.2l-11 5Z"/><path d="M4.5 10.2H3.2v3.6h1.3"/><path d="M15.5 9.2h2.3a2.8 2.8 0 0 1 0 5.6h-2.3"/><path d="M7 14.2v4.6h2.6v-3.4"/>',
        'key' => '<circle cx="8.4" cy="15.6" r="3.4"/><path d="m10.9 13.1 7.6-7.6"/><path d="m15.6 8.4 2.2 2.2"/><path d="m17.4 6.6 2 2"/>',
        'play' => '<path d="M8 5.5v13l10-6.5Z"/>',
    ];
    $path = $icons[$name] ?? $icons['spark'];
    return '<svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' . $path . '</svg>';
}

function layout_nav_groups(): array
{
    return [
        [
            'label' => 'OVERVIEW',
            'items' => [
                ['key' => 'home', 'label' => '控制台', 'href' => 'index.php', 'icon' => 'home'],
            ],
        ],
        [
            'label' => 'ACCOUNT',
            'items' => [
                ['key' => 'profile', 'label' => '我的账号', 'href' => 'pages/profile.php', 'icon' => 'user'],
                ['key' => 'history', 'label' => 'Rating 记录', 'href' => 'pages/rating-history.php', 'icon' => 'wave'],
                ['key' => 'settings', 'label' => '用户设置', 'href' => 'pages/settings.php', 'icon' => 'gem'],
            ],
        ],
        [
            'label' => 'RANKING',
            'items' => [
                ['key' => 'ranking', 'label' => 'Rating 排行榜', 'href' => 'pages/ranking.php', 'icon' => 'trophy'],
                ['key' => 'songs', 'label' => '单曲 Rating 榜', 'href' => 'pages/songs-ranking.php', 'icon' => 'chart'],
            ],
        ],
    ];
}

function page_start(array $options = []): void
{
    $config = app_config();
    $siteName = (string)($config['site_name'] ?? 'Paradigm Reboot Server');
    $siteSubtitle = (string)($config['site_subtitle'] ?? 'PARADIGM USER CENTER');

    $title = (string)($options['title'] ?? $siteName);
    $heading = (string)($options['heading'] ?? $title);
    $eyebrow = (string)($options['eyebrow'] ?? 'PARADIGM USER CENTER');
    $subtitle = (string)($options['subtitle'] ?? '');
    $active = (string)($options['active'] ?? '');
    $bodyClass = (string)($options['body_class'] ?? 'app-body');

    $user = current_user();
    $isAdmin = $user !== null && !empty($user['is_admin']);
    $notifications = [];
    $unreadCount = 0;
    if ($user !== null) {
        $notifications = notification_list_for_user((string)$user['id'], 10);
        $unreadCount = notification_unread_count((string)$user['id']);
    }

    echo '<!DOCTYPE html><html lang="zh-CN"><head>';
    echo '<meta charset="UTF-8">';
    echo '<meta name="viewport" content="width=device-width, initial-scale=1.0">';
    echo '<meta name="color-scheme" content="dark">';
    echo '<meta name="csrf-token" content="' . e(csrf_token()) . '">';
    echo '<title>' . e($title) . ' · ' . e($siteName) . '</title>';
    echo '<link rel="stylesheet" href="' . e(asset_url('assets/style.css')) . '">';
    echo '<link rel="stylesheet" href="' . e(asset_url('assets/theme.css')) . '">';
    echo '<link rel="icon" href="' . e(asset_url('assets/favicon.svg')) . '" type="image/svg+xml">';
    echo '</head><body class="' . e($bodyClass) . '">';
    echo '<div class="app-shell">';

    echo '<aside class="sidebar" id="sidebar">';
    echo '<a class="brand" href="' . e(url('index.php')) . '">';
    echo '<span class="brand-mark">PR</span>';
    echo '<span class="brand-text"><strong>' . e($siteName) . '</strong><small>' . e($siteSubtitle) . '</small></span>';
    echo '</a>';

    echo '<nav class="side-nav" aria-label="主导航">';
    foreach (layout_nav_groups() as $group) {
        echo '<div class="nav-group"><div class="nav-group-label">' . e($group['label']) . '</div>';
        foreach ($group['items'] as $item) {
            $isActive = $active === $item['key'];
            echo '<a class="nav-link' . ($isActive ? ' is-active' : '') . '" href="' . e(url($item['href'])) . '">';
            echo nav_icon($item['icon']) . '<span>' . e($item['label']) . '</span><span class="nav-glow" aria-hidden="true"></span>';
            echo '</a>';
        }
        echo '</div>';
    }
    if ($isAdmin) {
        echo '<div class="nav-group"><div class="nav-group-label">ADMIN</div>';
        echo '<a class="nav-link' . ($active === 'admin' ? ' is-active' : '') . '" href="' . e(url('admin/index.php')) . '">';
        echo nav_icon('shield') . '<span>管理后台</span>';
        if ($active !== 'admin') {
            echo '<span class="nav-dot" aria-hidden="true"></span>';
        }
        echo '<span class="nav-glow" aria-hidden="true"></span></a></div>';
    }
    echo '</nav>';

    echo '<div class="side-foot">';
    if ($user !== null) {
        echo '<div class="side-user">';
        render_user_avatar($user, 'avatar avatar-sm');
        echo '<span class="side-user-main"><span class="side-user-name">' . e(user_display_name($user)) . '</span>';
        echo '<span class="side-user-meta">UID ' . e(user_uid_label($user)) . ' · Rating ' . e(format_rating((int)$user['rating'])) . '</span></span>';
        if ($isAdmin) {
            echo '<span class="mini-badge">ADMIN</span>';
        }
        echo '</div>';
    }
    echo '<a class="side-logout" href="' . e(url('actions/logout.php')) . '">' . nav_icon('logout') . '<span>退出登录</span></a>';
    echo '<div class="side-signature">PARADIGM · RE:BOOT</div>';
    echo '</div></aside>';
    echo '<div class="sidebar-scrim" id="sidebar-scrim" hidden></div>';

    echo '<div class="app-main">';
    echo '<header class="topbar">';
    echo '<button type="button" class="icon-btn nav-toggle" id="nav-toggle" aria-label="打开导航" aria-controls="sidebar" aria-expanded="false">' . nav_icon('menu') . '</button>';
    echo '<div class="topbar-title"><span class="eyebrow">' . e($eyebrow) . '</span><h1>' . e($heading) . '</h1>';
    if ($subtitle !== '') {
        echo '<p>' . e($subtitle) . '</p>';
    }
    echo '</div>';
    echo '<div class="topbar-side">';
    if ($user !== null) {
        echo '<div class="notify" id="notify">';
        echo '<button type="button" class="icon-btn notify-toggle" id="notify-toggle" aria-label="通知" aria-controls="notify-panel" aria-expanded="false" title="通知">' . nav_icon('bell');
        if ($unreadCount > 0) {
            echo '<span class="notify-badge">' . ($unreadCount > 99 ? '99+' : $unreadCount) . '</span>';
        }
        echo '</button>';
        echo '<div class="notify-panel" id="notify-panel" hidden>';
        echo '<div class="notify-head"><strong>通知</strong>';
        if ($unreadCount > 0) {
            echo '<button type="button" class="notify-read-all" id="notify-read-all" data-endpoint="' . e(url('api/notifications_read.php')) . '" data-csrf="' . e(csrf_token()) . '">全部已读</button>';
        }
        echo '</div><div class="notify-list">';
        if ($notifications === []) {
            echo '<div class="notify-empty">暂无通知</div>';
        } else {
            foreach ($notifications as $notification) {
                $isUnread = empty($notification['is_read']);
                echo '<article class="notify-item' . ($isUnread ? ' is-unread' : '') . '">';
                echo '<div class="notify-item-head"><strong>' . e((string)$notification['title']) . '</strong><span>' . e(format_dt((string)$notification['created_at'])) . '</span></div>';
                echo '<p>' . nl2br(e((string)$notification['body'])) . '</p>';
                echo '</article>';
            }
        }
        echo '</div></div></div>';
    }
    echo '<div class="night-clock" title="服务器时间"><span class="clock-dot" aria-hidden="true"></span><span class="clock-time" id="night-clock">' . e(date('H:i')) . '</span></div>';
    echo '<a class="icon-btn topbar-logout" href="' . e(url('actions/logout.php')) . '" title="退出登录" aria-label="退出登录">' . nav_icon('logout') . '</a>';
    echo '</div></header>';

    echo '<main class="content"><div class="page-stack">';
    render_flashes();
}

function page_end(array $scripts = []): void
{
    echo '</div></main>';
    echo '<footer class="app-footer"><span>' . e((string)(app_config()['site_name'] ?? 'Paradigm Reboot Server')) . ' · ' . e((string)(app_config()['site_subtitle'] ?? 'PARADIGM USER CENTER')) . '</span><span class="footer-mark">PR</span></footer>';
    echo '</div></div>';
    echo '<script src="' . e(asset_url('assets/main.js')) . '"></script>';
    foreach ($scripts as $script) {
        echo '<script src="' . e(asset_url((string)$script)) . '"></script>';
    }
    echo '</body></html>';
}

function auth_page_start(array $options = []): void
{
    $config = app_config();
    $siteName = (string)($config['site_name'] ?? 'Paradigm Reboot Server');
    $title = (string)($options['title'] ?? '登录');
    $heading = (string)($options['heading'] ?? $title);
    $subtitle = (string)($options['subtitle'] ?? '');
    $kicker = (string)($options['kicker'] ?? 'PARADIGM USER CENTER');

    echo '<!DOCTYPE html><html lang="zh-CN"><head>';
    echo '<meta charset="UTF-8">';
    echo '<meta name="viewport" content="width=device-width, initial-scale=1.0">';
    echo '<meta name="color-scheme" content="dark">';
    echo '<meta name="csrf-token" content="' . e(csrf_token()) . '">';
    echo '<title>' . e($title) . ' · ' . e($siteName) . '</title>';
    echo '<link rel="stylesheet" href="' . e(asset_url('assets/style.css')) . '">';
    echo '<link rel="stylesheet" href="' . e(asset_url('assets/theme.css')) . '">';
    echo '<link rel="icon" href="' . e(asset_url('assets/favicon.svg')) . '" type="image/svg+xml">';
    echo '</head><body class="auth-body">';
    echo '<div class="auth-shell">';

    echo '<section class="auth-visual">';
    echo '<div class="auth-grid" aria-hidden="true"></div>';
    echo '<div class="auth-orb auth-orb-a" aria-hidden="true"></div>';
    echo '<div class="auth-orb auth-orb-b" aria-hidden="true"></div>';
    echo '<div class="auth-visual-content">';
    echo '<span class="auth-kicker">' . e($kicker) . '</span>';
    echo '<h1>在数据的废墟中，<br>继续写下你的旋律。</h1>';
    echo '<p>记录每一次 Rating 突破，查看属于自己的服务器名次。<br>这里是由 Paradigm Reboot Server 守护的用户中心。</p>';
    echo '<div class="auth-tags"><span>RATING</span><span>RANKING</span><span>PARADIGM</span></div>';
    echo '</div>';
    echo '<span class="auth-vertical" aria-hidden="true">RE:BOOT</span>';
    echo '<div class="auth-corner auth-corner-tl" aria-hidden="true"></div>';
    echo '<div class="auth-corner auth-corner-br" aria-hidden="true"></div>';
    echo '</section>';

    echo '<section class="auth-panel"><div class="auth-card">';
    echo '<a class="auth-brand" href="' . e(url('index.php')) . '">';
    echo '<span class="brand-mark brand-mark-sm">PR</span><span class="auth-brand-text">' . e($siteName) . '</span></a>';
    echo '<h2 class="auth-title">' . e($heading) . '</h2>';
    if ($subtitle !== '') {
        echo '<p class="auth-sub">' . e($subtitle) . '</p>';
    }
    render_flashes();
}

function auth_page_end(array $scripts = []): void
{
    echo '</div></section></div>';
    echo '<script src="' . e(asset_url('assets/main.js')) . '"></script>';
    foreach ($scripts as $script) {
        echo '<script src="' . e(asset_url((string)$script)) . '"></script>';
    }
    render_turnstile_script();
    render_turnstile_reset_after_post();
    echo '</body></html>';
}

function render_empty_state(string $title, string $text = '', string $icon = 'spark'): void
{
    echo '<div class="empty-state"><span class="empty-icon">' . nav_icon($icon) . '</span><strong>' . e($title) . '</strong>';
    if ($text !== '') {
        echo '<p>' . e($text) . '</p>';
    }
    echo '</div>';
}

function render_pagination(int $page, int $totalPages, callable $urlFor): void
{
    if ($totalPages <= 1) {
        return;
    }
    $page = max(1, min($page, $totalPages));
    $numbers = [1, $totalPages];
    for ($i = $page - 1; $i <= $page + 1; $i++) {
        if ($i >= 1 && $i <= $totalPages) {
            $numbers[] = $i;
        }
    }
    $numbers = array_values(array_unique($numbers));
    sort($numbers);

    echo '<nav class="pagination" aria-label="分页">';
    if ($page > 1) {
        echo '<a class="page-btn page-arrow" href="' . e($urlFor($page - 1)) . '" aria-label="上一页">' . nav_icon('arrow') . '</a>';
    } else {
        echo '<span class="page-btn page-arrow is-disabled">' . nav_icon('arrow') . '</span>';
    }
    $last = 0;
    foreach ($numbers as $number) {
        if ($last > 0 && $number > $last + 1) {
            echo '<span class="page-gap">…</span>';
        }
        if ($number === $page) {
            echo '<span class="page-btn is-active" aria-current="page">' . $number . '</span>';
        } else {
            echo '<a class="page-btn" href="' . e($urlFor($number)) . '">' . $number . '</a>';
        }
        $last = $number;
    }
    if ($page < $totalPages) {
        echo '<a class="page-btn page-arrow is-next" href="' . e($urlFor($page + 1)) . '" aria-label="下一页">' . nav_icon('arrow') . '</a>';
    } else {
        echo '<span class="page-btn page-arrow is-next is-disabled">' . nav_icon('arrow') . '</span>';
    }
    echo '</nav>';
}

function render_admin_tabs(string $active): void
{
    $tabs = [
        ['key' => 'overview', 'label' => '总览', 'href' => 'admin/index.php'],
        ['key' => 'users', 'label' => '用户管理', 'href' => 'admin/users.php'],
        ['key' => 'invites', 'label' => '邀请码', 'href' => 'admin/invites.php'],
        ['key' => 'notifications', 'label' => '通知', 'href' => 'admin/notifications.php'],
        ['key' => 'players', 'label' => '玩家工具', 'href' => 'admin/players.php'],
        ['key' => 'system', 'label' => '系统工具', 'href' => 'admin/system.php'],
    ];
    echo '<div class="subnav">';
    foreach ($tabs as $tab) {
        echo '<a class="subnav-link' . ($active === $tab['key'] ? ' is-active' : '') . '" href="' . e(url($tab['href'])) . '">' . e($tab['label']) . '</a>';
    }
    echo '</div>';
}

function render_page_hero(string $eyebrow, string $title, string $text = '', array $actions = []): void
{
    echo '<section class="page-hero"><div class="page-hero-main">';
    echo '<span class="eyebrow">' . e($eyebrow) . '</span><h2>' . e($title) . '</h2>';
    if ($text !== '') {
        echo '<p>' . e($text) . '</p>';
    }
    echo '</div>';
    if ($actions !== []) {
        echo '<div class="page-hero-actions">';
        foreach ($actions as $action) {
            echo '<a class="btn ' . e($action['class'] ?? 'btn-ghost') . '" href="' . e($action['href']) . '">' . e($action['label']) . '</a>';
        }
        echo '</div>';
    }
    echo '<span class="page-hero-mark" aria-hidden="true">PR</span></section>';
}

function render_frame_chip(array $frame): void
{
    echo '<span class="frame-chip frame-' . e($frame['key']) . '">' . e(rating_frame_label($frame)) . '</span>';
}
