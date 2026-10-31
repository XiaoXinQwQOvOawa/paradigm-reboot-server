# Paradigm Reboot Server · 用户中心（PHP 8）

放在 `public/` 目录中的独立网站，**不需要**注册到 Node 服务器的 `main.ts`。
直接连接游戏服务器的 MySQL，复用同一套 `users` / `play_results` 数据。

## 功能

- 登录 / 注册（邮箱验证码 + 邀请码 + 可选 Cloudflare Turnstile）
- 找回密码：通过注册邮箱发送一次性重置链接
- 控制台：Rating、服务器名次、服务器概况、Rating 前五
- 我的账号：UID（游戏内 `#编号`）、用户名、邮箱、AC / DP / NAVI、最佳成绩与最近成绩
- 用户设置：
  - 修改 AC / DP（1-100000）与 NAVI（1-1000000）
  - 修改网站 / 游戏密码（bcrypt）
  - 首次设置游戏内用户名（之后不可改名）
  - 绑定 / 解绑 QQ 头像
- **Rating 排行榜**：按总 Rating 排序，支持用户名搜索、段位筛选、分页
- **单曲 Rating 榜**：全服最高单曲成绩
- 玩家公开档案：Rating、段位进度、最佳成绩、最近成绩与 Rating 曲线
- **Rating 记录**：服务器写入的 `rating_history`
- 网站通知：管理员发布公告，右上角铃铛查看并标记已读
- 管理后台：
  - 总览：用户、邀请码、最高 Rating、最近注册
  - 用户管理：搜索、设为管理员、封禁网站访问、删除账号
  - 邀请码：批量生成 / 删除 / 筛选
  - 通知：发布 / 停用 / 删除
  - 玩家工具：货币、密码、用户名、封禁、删除成绩并重算 Rating
  - 系统工具：数据表概况、配置状态、全量 Rating 重算

> **UID**：网站展示的 UID 是游戏内的 `usernameCode`，即 `#1`、`#2`……
> `usernameCode` 是按用户名分别分配的（不同用户名可能都有 `#1`），
> 不是数据库里的 24 位内部 ID；后台表单仍然使用内部 ID 定位账号。
>
> **管理员 #1**：网站展示的 UID #1 就是你的游戏账号；管理员权限通过
> `public/config.php` 的 `admin_emails`（填写 #1 账号的邮箱）或 `web_admins` 表授予。
> 不要把 `admin_uids` 设为 `[1]`：`usernameCode` 是按用户名分配的，
> 任何新玩家选一个独特用户名都可能拿到 #1，从而获得管理员权限。
> 如果确实要按 #编号授权，请确保服务器只允许受控用户名注册。

## 环境要求

- PHP >= 8.1，扩展：`pdo_mysql`、`curl`、`session`（`mbstring` 可选）
- MySQL 8.0（由 Node 游戏服务器初始化）
- Node 游戏服务器正在运行（网站直接读它的数据库；不需要调用它的 HTTP 接口）
- Apache / Nginx 站点根目录指向 `public/`

## 安装

1. 复制配置：

   ```bash
   cp public/config.example.php public/config.php
   ```

2. 编辑 `public/config.php`：

   - `db`：与游戏服务器 `.env` 的 `MYSQL_*` 一致
   - `default_ac` / `default_dp` / `default_navi`：与 `.env` 的 `CONFIG_DEFAULT_*` 一致
   - `resend`：Resend API Key 与发件地址（和 Node 服务器共用即可）
   - `site_url`：站点对外地址，用于密码重置邮件；留空时自动推断
   - `admin_emails` / `admin_uids`：管理员邮箱与 UID；默认 `admin_uids = [1]`
   - `invite_required`：是否要求邀请码
   - `turnstile`：可选的人机验证
   - `game_data_dir`：默认 `../data`（`songs.json` 所在目录）

3. 确保 Node 服务器至少启动过一次，数据库表和 `rating_history` 已创建。

4. 站点根目录指向 `public/`，并禁止访问 `includes/` 与 `config.php`。

   Nginx 示例：

   ```nginx
   root /www/wwwroot/paradigm-server/public;
   index index.php;

   location ^~ /includes/ { deny all; }
   location = /config.php { deny all; }

   location ~ \.php$ {
       include fastcgi_params;
       fastcgi_param SCRIPT_FILENAME $document_root$fastcgi_script_name;
       fastcgi_pass unix:/run/php/php8.1-fpm.sock;
   }
   ```

   Apache 直接使用自带的 `.htaccess` 即可。

5. 浏览器打开站点，使用游戏账号的邮箱与密码登录。

6. 生成邀请码：登录后进入「管理后台 → 邀请码」批量生成。

## 与游戏服务器的关系

- **注册**：网站直接向 `users` 写入新账号（bcrypt 密码、初始 AC/DP/NAVI、BGDefault 背景）。
  游戏内注册已关闭时，网站是唯一注册入口。
- **密码**：`password_hash(PASSWORD_BCRYPT)` 生成 `$2y$` 哈希；
  Node 的 bcryptjs 可以验证。已有 bcryptjs 的 `$2b$` 哈希在 PHP 侧也有兼容回退。
- **货币**：直接 `JSON_SET(data, '$.eco.ac/dp/navi')`，重新登录游戏后生效。
- **用户名**：首次设置时写入 `username` / `username_code` 并标记 `hasSetUsername = true`。
- **Rating**：网页按游戏服务器相同规则重算（每个谱面最高分，15 首最新赛季 + 35 首其它）。
- **Rating 历史**：Node 服务器在 Rating 变化时写入 `rating_history`；网站只读。
  首次打开记录页时，如果该玩家还没有历史，会补一条当前 Rating 作为起点。
- **网站自建表**：`web_invites`、`web_profiles`、`web_bans`、`web_admins`、
  `web_notifications`、`web_notification_reads`、`web_password_resets`、`rating_history`，
  首次访问时自动 `CREATE TABLE IF NOT EXISTS`。

## 日常维护

- 修改 `public/config.php` 的 `site_url` 后，密码重置邮件链接才会使用固定域名。
- 删除账号会清理该玩家的成绩、存档、排名记录、Rating 历史、网站资料与邀请码占用。
- 网站封禁只影响网站登录，不会直接封禁游戏账号；封禁后该玩家的网站会话会失效。
- 修改密码不会让已签发的游戏 JWT 立即失效，最多等到 token 过期（默认 1 天）。
- `rating_history` 会随成绩上传持续增长，可按需清理旧数据。

## 与参考站（Arcaea 用户中心）的差异

参考站中的以下功能依赖 Arcaea 特有的数据表，本网站不适用，因此未实现：

- 官服 `st3` / `un` 存档导入
- 全解开关
- 歌曲 / 角色 / 物品 / 兑换码等内容管理
- #框画廊（本网站改用「单曲 Rating 榜」）
