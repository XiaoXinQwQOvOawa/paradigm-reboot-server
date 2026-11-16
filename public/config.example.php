<?php
declare(strict_types=1);

/**
 * Paradigm Reboot Server · 用户中心配置模板
 *
 * 复制为 public/config.php 后填写。真实的 config.php 已被 .gitignore 忽略。
 * 直接访问本文件不会输出任何内容。
 */

if (!defined('PARADIGM_WEB')) {
    http_response_code(404);
    exit;
}

return [
    /* ============================ 站点 ============================ */

    'site_name'     => 'Paradigm Reboot Server',
    'site_subtitle' => 'PARADIGM USER CENTER',
    'timezone'      => 'Asia/Shanghai',

    /*
     * 站点对外地址，例如 https://paradigm.example.com。
     * 密码重置邮件里的链接优先使用它；留空时按当前请求自动推断。
     */
    'site_url' => '',

    /* ============================ 数据库 ============================ */

    /*
     * 与游戏服务器 .env 中的 MYSQL_* 保持一致。
     * 需要 PHP 的 pdo_mysql 扩展。
     */
    'db' => [
        'host'     => '127.0.0.1',
        'port'     => 3306,
        'user'     => 'paradigm',
        'password' => '',
        'database' => 'paradigm',
        'charset'  => 'utf8mb4',
    ],

    /*
     * 游戏数据目录（songs.json 所在位置），用于把 chart_id 映射到曲名/定数。
     * 默认是仓库根目录的 data/。
     */
    'game_data_dir' => __DIR__ . '/../data',

    /*
     * 新账号的初始货币，需要与服务端 .env 的
     * CONFIG_DEFAULT_AC / CONFIG_DEFAULT_DP / CONFIG_DEFAULT_NAVI 保持一致。
     */
    'default_ac'   => 100000,
    'default_dp'   => 10000,
    'default_navi' => 0,

    /* ============================ 邮件（Resend） ============================ */

    'resend' => [
        'enabled' => true,
        'api_key' => '',
        'from'    => 'no-reply@example.com',
        'api_url' => 'https://api.resend.com/emails',
    ],

    /* 验证码有效期 / 重发冷却 / 同一浏览器每日发送上限（秒） */
    'email' => [
        'code_ttl'          => 600,
        'resend_cooldown'   => 60,
        'daily_limit'       => 20,
    ],

    /* ============================ 会话 ============================ */

    'session_name'      => 'paradigm_web',
    'session_lifetime'  => 60 * 60 * 24 * 30,

    /*
     * 文件会话的保存目录，留空时使用系统临时目录下的 paradigm_web_sessions。
     * 仅在 session_handler = files 时生效。
     */
    'session_save_path' => '',

    /*
     * 会话存储方式：
     * - files：PHP 文件会话（默认，无需额外服务）
     * - redis：使用 Redis 存储会话
     *
     * 程序会显式覆盖 php.ini 的 session.save_handler。
     * 服务器 php.ini 若配置了 session.save_handler = redis 但 Redis 未运行时，
     * 页面会出现 "session_start(): Redis connection not available" 警告；
     * 保持本项为 files 即可解决。选择 redis 时若连接失败也会自动回退 files。
     */
    'session_handler' => 'files',

    /*
     * session_handler = redis 时使用。需要 phpredis 扩展。
     * password 为空表示无密码；database、timeout、prefix 可选。
     */
    'session_redis' => [
        'host'     => '127.0.0.1',
        'port'     => 6379,
        'password' => '',
        'database' => 0,
        'timeout'  => 1.0,
        'prefix'   => 'paradigm_sess:',
    ],

    /* ============================ 密码重置 ============================ */

    'password_reset_ttl'             => 1800,
    'password_reset_cooldown'        => 300,
    'password_reset_resend_cooldown' => 60,

    /* ============================ 注册 ============================ */

    /*
     * 是否要求网站邀请码。游戏内注册已经关闭，网站是唯一的注册入口；
     * 设为 false 时任何邮箱验证通过的人都能注册。
     */
    'invite_required' => true,

    /*
     * 管理员邮箱列表（大小写不敏感）。也可以往 web_admins 表插入 user_id。
     * 第一个管理员建议先填在这里，登录后在后台给自己加管理员。
     */
    'admin_emails' => [
        // 'you@example.com',
    ],

    /*
     * 直接按游戏内 #编号指定管理员。
     *
     * usernameCode 现在按注册顺序在全服唯一分配、注册后固定不变，#1 就是
     * 第一个注册的账号。按 #编号授权只影响该账号，不再有“新玩家也能拿到
     * #1”的问题；仍建议优先使用 admin_emails 或 web_admins 表。
     */
    'admin_uids' => [],

    /* ============================ Cloudflare Turnstile ============================ */

    'turnstile' => [
        'enabled'    => false,
        'site_key'   => '',
        'secret_key' => '',
        'verify_url' => 'https://challenges.cloudflare.com/turnstile/v0/siteverify',
    ],

    /* ============================ 段位 / 分页 ============================ */

    /*
     * Rating 段位（显示值 = 数据库 rating / 100000）。
     * key 需要与 assets/style.css 的 frame-* 配色对应。
     */
    'rating_frames' => [
        ['key' => 'black3', 'label' => '16.500 以上',   'min' => 16.50],
        ['key' => 'black2', 'label' => '15.500—16.499', 'min' => 15.50],
        ['key' => 'black1', 'label' => '14.500—15.499', 'min' => 14.50],
        ['key' => 'red',    'label' => '12.500—14.499', 'min' => 12.50],
        ['key' => 'purple', 'label' => '10.500—12.499', 'min' => 10.50],
        ['key' => 'blue',   'label' => '8.000—10.499',  'min' => 8.00],
        ['key' => 'green',  'label' => '5.000—7.999',   'min' => 5.00],
        ['key' => 'grey',   'label' => '0.000—4.999',   'min' => 0.00],
    ],

    'ranking_page_size' => 20,
    'songs_page_size'   => 25,
];
