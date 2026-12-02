# Paradigm Reboot Server

《Paradigm: Reboot》的第三方服务端，用 Rust 重写。HTTP 路由、AES 信封、JWT 和 MySQL
文档结构都与 4.12.1 客户端保持兼容，配上打过补丁的客户端即可直接游玩。

- 单个二进制部署（Linux 静态构建），服务端本身不依赖 Node.js / PHP 运行时
- 游戏 API、管理 API、对战服务各占一个端口，互不干扰
- 启动时自动建库建表，并在后台重算全服 Rating
- 歌曲、商店、排位、热更资源都是普通 JSON / 文件，改完重启即生效

> 仅供自建服务器和学习研究使用。本项目与 TunerGames 无关。

## 功能

### 账号

- 邮箱验证码注册（默认关闭）、密码登录、邮箱验证码登录、刷新 Token、旧账号迁移
- bcrypt 密码哈希；HS256 JWT，会话 / 对战 Token 有效期 24 小时，API Token 12 小时
- 注册时按顺序分配全服唯一 UID（`username_code`），改名不改号

### 游戏

- 成绩上传与 Rating 计算：每个谱面取最高分；B15/B35 = 新赛季曲取 15 首 + 其它曲取 35 首
- 商店购买、AC → DP 兑换、称号 / 背景解锁与切换
- 排位赛：场次查询、开始、结算、奖励、剩余次数、排行榜
- 邮件：列表、已读、领取附件、收藏、删除、全服广播；附件支持称号、背景等物品
- 公告、存档同步、改名、货币增减
- Paradigm Online：订阅列表、购买、B50

### 对战

- HTTP：`/report`、`/init_client`、`/get_info`、`/rank_list`
- WebSocket：`/battle_ws`，服务端维护房间状态，带超时与掉线处理
- 可选外部 linker（`CROSS_DECODE_*`），用于跨服匹配

### 热更资源

- 按平台（`ios` / `android`）下发目录与校验和
- 资源下载支持 `Range` 断点续传
- 可以直接读本地目录，也可以经 `HOTASSETS_ORIGIN` 反代到 CDN

### 管理

- 账号查询、批量查询、注册、修改、删除，按邮箱操作
- 歌曲查询、成绩查询、Token 校验
- 独立端口，敏感操作由 `X-Api-Key` 保护

## 快速开始

### 环境要求

| 依赖 | 版本 |
| --- | --- |
| Rust | 1.80+（`rust-version` 已写入 `Cargo.toml`） |
| MySQL | 8.0（对 MariaDB 的排序规则做了自动回退，但以 MySQL 8.0 为准） |
| Resend | 可选；不填 API Key 时验证码只写日志 |

### 安装

```bash
git clone https://github.com/XiaoXinQwQOvOawa/paradigm-reboot-server.git
cd paradigm-reboot-server

cp config.example.env .env
# Windows PowerShell: Copy-Item config.example.env .env
```

编辑 `.env`，至少填好这几项：

```dotenv
JWT_SECRET=<随机长字符串>          # 必填
AES_KEY=<16 个 ASCII 字符>        # 必填，客户端请求/响应加密密钥
BATTLE_AES_KEY=<16 个 ASCII 字符> # 必填，对战接口加密密钥
API_KEY=<管理 API 密钥>            # 必填，否则管理 API 无法访问

MYSQL_HOST=127.0.0.1
MYSQL_PORT=3306
MYSQL_USER=root
MYSQL_PASSWORD=<数据库密码>
MYSQL_DATABASE=paradigm
```

`AES_KEY` / `BATTLE_AES_KEY` 必须是**恰好 16 字节**，因为客户端用 AES-128-CBC。
两把密钥用途不同：`AES_KEY` 对游戏 API，`BATTLE_AES_KEY` 对对战 HTTP / WebSocket；
补丁脚本里的 `--api-key` 只改前者，后者通常保持客户端自带的对战密钥（常见为
`paradigmbattle00`，与 `scripts/test_client_protocol.js` 的默认值一致）。
生成可用值：

```bash
openssl rand -hex 16   # JWT_SECRET
openssl rand -base64 12 # 16 字符，可用作 AES_KEY
```

### 运行

```bash
cargo run --release
# 或者
cargo build --release && ./target/release/paradigm-server
```

服务从**当前工作目录**读取 `.env`，所以要在仓库根目录（或部署目录）里启动。
日志级别用 `RUST_LOG` 控制，默认 `info,sqlx=warn`：

```bash
RUST_LOG=debug ./paradigm-server
```

### 首次启动会做什么

1. 校验配置：缺少 `JWT_SECRET`、AES 密钥长度不对会直接退出
2. 连接 MySQL，数据库不存在就创建（无权限时只警告；若库确实不存在，后续连接会失败）
3. 执行建表语句，已存在的表原样保留
4. 读取 `data/` 下的 JSON 数据，缺文件会报错退出
5. 同时监听三个端口，并在后台为所有账号重算 Rating

访问根路径 `/` 会返回一张 404 页面，服务本身没有网页首页。

## 配置项

| 变量 | 默认值 | 说明 |
| --- | --- | --- |
| `HOST` | `127.0.0.1` | 监听地址，对外部署改成 `0.0.0.0` |
| `PORT` | `3000` | 游戏 API 端口 |
| `API_PORT` | `3001` | 管理 API 端口 |
| `BATTLE_PORT` | `3002` | 对战 HTTP + WebSocket 端口 |
| `JWT_SECRET` | 空 | **必填**，JWT HS256 签名密钥 |
| `AES_KEY` | 空 | **必填**，16 字节，游戏接口的 AES-128-CBC 密钥 |
| `BATTLE_AES_KEY` | 空 | **必填**，16 字节，对战接口的 AES 密钥 |
| `API_KEY` | 空 | **必填**，管理 API 的 `X-Api-Key` |
| `MYSQL_HOST` | `127.0.0.1` | MySQL 地址 |
| `MYSQL_PORT` | `3306` | MySQL 端口 |
| `MYSQL_USER` | `root` | MySQL 用户 |
| `MYSQL_PASSWORD` | 空 | MySQL 密码 |
| `MYSQL_DATABASE` | `paradigm` | 库名，只允许字母、数字、下划线 |
| `MYSQL_CONNECTION_LIMIT` | `10` | 连接池大小 |
| `RESEND_API_KEY` | 空 | 留空时邮件只打印到日志，不真正发送 |
| `RESEND_FROM` | 空 | 发件地址 |
| `MAIL_DEBUG` | `false` | 为 `true` 时强制只打印、不发送邮件 |
| `PUBLIC_API_BASE` | 空 | 热更 URL 的对外前缀；留空时按请求的 Host 和 `X-Forwarded-Proto` 推断 |
| `HOTASSETS_ORIGIN` | 空 | 设置后热更目录 / 资源请求全部反代到该源站 |
| `CONFIG_DEFAULT_AC` | `0` | 新账号初始 AC |
| `CONFIG_DEFAULT_DP` | `0` | 新账号初始 DP |
| `CONFIG_DEFAULT_NAVI` | `0` | 新账号初始 NAVI |
| `PARADIGM_ONLINE_ENABLED` | `true` | 是否开放 Paradigm Online |
| `PARADIGM_ONLINE_FORCE_ACTIVE` | `false` | 强制所有账号视为已订阅 |
| `GAME_REGISTRATION_ENABLED` | `false` | 客户端内注册开关；关闭时用管理 API 建号 |
| `CROSS_DECODE_USE_LINKER` | `false` | 对战是否走外部 linker |
| `CROSS_DECODE_LINKER_URL` | 空 | linker 地址，启用 linker 时必填 |
| `CROSS_DECODE_LINKER_TOKEN` | 空 | linker token，启用 linker 时必填 |
| `DATA_DIR` | `data` | 游戏数据目录 |
| `ASSETS_DIR` | `assets` | 本地热更资源目录 |

`config.example.env` 里的 `TRUST_PROXY` 是旧配置残留，当前版本不读取。

## 目录结构

```text
src/
  main.rs          启动三个 HTTP 服务、后台任务
  config.rs        环境变量解析与校验
  crypto.rs        AES-128-CBC 信封
  db/              MySQL 连接、建库建表、JSON 文档存储
  models.rs        users / saves / plays / mails 等文档模型
  services/        账号、成绩、商店、邮件、公告、游戏数据
  http/            游戏 API、管理 API、对战、热更、404 首页
  battle/          对战房间管理与外部 linker 客户端
data/              歌曲、谱面、商店、排位、翻译、热更目录等 JSON
scripts/           客户端补丁、热更资源准备、数据工具
schema.sql         建库建表 SQL（服务启动时也会自动执行）
build.bat          Windows 下一键交叉编译 Linux 静态二进制
config.example.env 环境变量模板
```

## HTTP 接口

### 认证方式

| 接口 | 认证 |
| --- | --- |
| 游戏 API `/server/*`（热更下载接口除外）、`/user/refresh_token` | `X-Session: <authToken>`，请求 / 响应体为 AES-128-CBC 信封 |
| 游戏 API 注册 / 登录类 `/user/*`、`/global.json` | 明文 JSON，无需认证 |
| 对战服务 | `Authorization: Bearer <battleToken>`；HTTP 响应是明文 JSON，请求体可为 AES 信封或明文；WebSocket 消息双向 Base64 AES |
| 管理 API | `X-Api-Key: <API_KEY>`，明文 JSON（`/users/auth/login` 等登录接口除外） |

AES 信封格式：IV（16 字节）在前，随后是 PKCS#7 填充的密文；部分接口的请求体是
Base64 后的信封。`Content-Type: application/octet-stream` 时按密文解析，其它类型回退
为明文 JSON。

`/server/hotassets/download_catalog*` 和 `/server/hotassets/download_asset*` 是给客户端
下载用的，不需要 Token；其余 `/server/*` 都需要有效的 `X-Session`。

### 游戏 API（默认 `:3000`）

| 分组 | 路径 |
| --- | --- |
| 服务器信息 | `/global.json`、`/server/check` |
| 注册 | `/user/register/send_code`、`/user/register/verify`、`/user/register/confirm` |
| 登录 | `/user/login/status`、`/user/login/password`、`/user/login/email/send_code`、`/user/login/email/confirm`、`/user/migration`、`/user/refresh_token` |
| 用户 | `/server/user/`：`login`、`init_client`、`get_info`、`set_name`、`add_coin`、`get_anno_list`、`read_anno`、`get_style_list`、`unlock_style`、`update_style`、`read_style` |
| 存档 | `/server/user/update_save`、`/server/user/sync_save` |
| 成绩 | `/server/play/upload_result`、`/server/play/get_best` |
| 排位 | `/server/rank/special_rank_remain`、`/server/rank/list`、`/server/rank/query_info`、`/server/rank/start_play`、`/server/rank/rank_result` |
| 商店 | `/server/shop/get_list`、`/server/shop/purchase`、`/server/shop/buy_coin` |
| 邮件 | `/server/mail/get_list`、`/server/mail/read_mail`、`/server/mail/get_mail_item`、`/server/mail/set_favorite`、`/server/mail/delete_mail`、`/server/mail/delete_all` |
| Paradigm Online | `/server/prdonline/purchase_list`、`/server/prdonline/get_b50`、`/server/prdonline/purchase` |
| 热更 | `/server/hotassets/`：`catalog`、`sign`、`translation`、`songmeta`、`download_catalog/{platform}`、`download_catalog_checksum/{platform}`、`download_asset/{platform}/{path}` |
| 活动 | `/server/main05_event/*`、`/server/maimaipass_event/status` |

### 管理 API（默认 `:3001`）

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| `POST` | `/users/auth/register` | 邮箱 + 密码建号 |
| `POST` | `/users/auth/login` | 登录，返回 API Token |
| `POST` | `/users/auth/email/send_code` | 发送验证码 |
| `POST` | `/users/auth/email/confirm` | 验证码换 Token |
| `POST` | `/users/auth/api_key` | 用 API Key 为指定邮箱签发 Token |
| `GET` | `/users/token/me?authToken=` | 用 Token 换账号信息 |
| `GET` | `/users/batch?userIds=` | 批量查询 |
| `GET` / `PATCH` / `DELETE` | `/users/{user_id}` | 查询、修改、删除账号 |
| `GET` / `PATCH` | `/users/email/{email}` | 按邮箱查询、修改 |
| `GET` | `/songs/query` | 歌曲查询 |
| `GET` | `/plays/query` | 成绩查询 |

建号示例：

```bash
curl -X POST http://127.0.0.1:3001/users/auth/register \
  -H "X-Api-Key: $API_KEY" \
  -H "Content-Type: application/json" \
  -d '{"email":"player@example.com","password":"passw0rd"}'
```

管理 API 权限很大，只监听内网或本机，不要暴露到公网。

### 对战服务（默认 `:3002`）

| 路径 | 说明 |
| --- | --- |
| `/report` | 上报对战成绩 |
| `/init_client` | 初始化玩家信息 |
| `/get_info` | 查询玩家 / 房间信息 |
| `/rank_list` | 对战排行榜 |
| `/battle_ws` | 房间 WebSocket |

## 客户端补丁

仓库自带 4.12.1 客户端补丁脚本，要求 Python 3。

### Android APK

```bash
python scripts/patch_client.py \
  --input Paradigm_4.12.1.apk \
  --output Paradigm_patched.apk \
  --api-base http://192.168.1.10:3000 \
  --battle-base http://192.168.1.10:3002 \
  --api-key paradigmapikey00
```

脚本会改写 `global-metadata.dat` 里的接口地址、替换 16 字节的
`NetworkUtils.key`，并 NOP 掉两处 `OTP.Get` 调用。`--api-key` 必须与服务端
`AES_KEY` 完全一致。之后还需要重新签名：

```bash
zipalign -p -f 4 Paradigm_patched.apk Paradigm_aligned.apk
apksigner sign --ks release.jks --out Paradigm_signed.apk Paradigm_aligned.apk
```

想保留客户端原本的 OTP 派生密钥，就加 `--keep-otp`，此时服务端 `AES_KEY` 必须设成
`Paradigm9537c1fa`。

### iOS IPA

```bash
python scripts/patch_ipa.py \
  --input decrypted.ipa \
  --output Paradigm_patched.ipa \
  --api-base https://api.example.com \
  --battle-base https://battle.example.com \
  --api-key paradigmapikey00
```

除地址和密钥外，还会 NOP 掉 `UnityFramework` 里的两处 `OTP.Get`、去掉失效的代码
签名，并在使用明文 `http://` 时补 ATS 例外。输出是未签名 IPA，需要自己重签
（Sideloadly、AltStore、TrollStore、eSign、ldid 均可）。

### 只有散文件时

手头没有 APK，只有解包出来的 `global-metadata.dat` 和 `libil2cpp.so` 时：

```bash
python scripts/patch_loose_files.py \
  --metadata global-metadata.dat \
  --library libil2cpp.so \
  --api-base https://api.example.com \
  --battle-base https://battle.example.com \
  --out-dir patched
```

## 热更资源

客户端请求的目录结构是：

```text
<ASSETS_DIR>/<platform>/<asset path>
<DATA_DIR>/catalog/<platform>/catalog.json
<DATA_DIR>/catalog/<platform>/catalog_checksum.json
<DATA_DIR>/catalog/metadata.json
```

两种部署方式：

1. **服务端直出**：把资源放进 `ASSETS_DIR`（默认 `assets/`），目录和校验和放在
   `data/catalog/`。不设置 `HOTASSETS_ORIGIN` 时由 Rust 进程直接读文件并支持 Range。
2. **CDN 反代**：设置 `HOTASSETS_ORIGIN=https://cdn.example.com`，服务端会把
   `/catalog/...` 和 `/assets/...` 请求转发过去，客户端拿到的也是 CDN 地址。

从手机数据目录生成 CDN 可用的资源树：

```bash
python scripts/prepare_hotassets.py \
  --source "/path/to/Android/data/com.tunergames.paradigm/files/assetpacks" \
  --out "./hotassets"
```

脚本会生成 `catalog/{android,ios}/` 和 `assets/{android,ios}/`，默认硬链接 bundle
省磁盘，跨卷时加 `--copy`。

## 构建与部署

### Windows 交叉编译 Linux 静态二进制

`build.bat` 用 [cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild) 和
[zig](https://ziglang.org/) 生成 `x86_64-unknown-linux-musl` 静态可执行文件，不需要
WSL 或 Docker。

```bat
build.bat
```

构建机需要：`rustup`、`zig` 在 `PATH` 里、已安装 `cargo-zigbuild`
（`cargo install cargo-zigbuild`）。脚本发现目标缺失时会自动 `rustup target add`。

产物目录：

```text
dist/
  paradigm-server        静态 ELF 64-bit x86-64，已 strip
  .env                   从 .env 复制（没有则用 config.example.env）
  data/                  歌曲、排位、商店、热更目录等
  assets/                存在时一并复制
  schema.sql
  README.md
```

手动构建等价命令：

```bash
rustup target add x86_64-unknown-linux-musl
cargo install cargo-zigbuild
cargo zigbuild --release --target x86_64-unknown-linux-musl
```

在 Windows 上手动执行时要先把 `TMP` / `TEMP` 指到仓库内的目录（`build.bat` 已经这么
做了），否则 zig 可能拒绝使用系统临时目录。

### 上线

把整个 `dist` 目录传上去，然后：

```bash
chmod +x paradigm-server
./paradigm-server
```

systemd 示例：

```ini
[Unit]
Description=Paradigm Reboot Server
After=network.target mysql.service

[Service]
Type=simple
WorkingDirectory=/opt/paradigm
ExecStart=/opt/paradigm/paradigm-server
Restart=on-failure
RestartSec=3
Environment=RUST_LOG=info,sqlx=warn

[Install]
WantedBy=multi-user.target
```

`WorkingDirectory` 必须是放 `.env` 的目录。反向代理时记得保留 `Host` 和
`X-Forwarded-Proto`；在 battle 的 `server` 块里，所有路径都要转发到 `:3002`，
其中 `/battle_ws` 还需要 `Upgrade` / `Connection` 头：

```nginx
# 对战端口上的其余接口
location / {
    proxy_pass http://127.0.0.1:3002;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-Proto $scheme;
}

# WebSocket
location = /battle_ws {
    proxy_pass http://127.0.0.1:3002;
    proxy_http_version 1.1;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-Proto $scheme;
    proxy_set_header Upgrade $http_upgrade;
    proxy_set_header Connection "upgrade";
}
```

## 数据与数据库

### 数据目录

`DATA_DIR`（默认 `data/`）必须完整，启动时缺文件会直接报错退出。需要的文件包括
`songs.json`、`songmeta.json`、`titles.json`、`backgrounds.json`、`purchases.json`、
`gears.json`、`ranks.json`、`battle.json`、`announcements.json`、`translation.json`、
`prdonline_purchases.json`，以及 `catalog/metadata.json`、
`catalog/{ios,android}/catalog.json` 和对应的 `catalog_checksum.json`。

仓库的 `.gitignore` 忽略了整个 `/data`，只有部分文件被强制入库；克隆后如果
`data/catalog/` 是空的，需要自己补上。设置 `HOTASSETS_ORIGIN` 只改变资源请求的去向，
启动时仍然会读取本地 catalog 文件。

### 表

服务启动时自动创建，`schema.sql` 只是一份等价的建库脚本：

| 表 | 内容 |
| --- | --- |
| `users` | 账号、Rating、对战 Rating、JSON 文档（货币 / 收藏 / 样式） |
| `user_saves` | 每个账号一份存档 JSON |
| `play_results` | 成绩与单谱 Rating |
| `mails` | 邮件，支持广播与过期时间 |
| `verifies` | 邮箱验证码 |
| `rank_plays` | 排位赛记录 |
| `battle_participations` | 对战参与记录 |
| `rating_history` | Rating 变化历史 |

### 老库迁移

早期版本的 UID 是按用户名后缀分配的。要改成按注册顺序的全服编号，先备份、停服，
再执行：

```bash
mysqldump -h127.0.0.1 -u<user> -p paradigm users > users_backup.sql
mysql -h127.0.0.1 -u<user> -p paradigm < scripts/migrate_uid_registration_order.sql
```

脚本会把现有账号按 `created_at` 重排成 1..N，并把 `username_code` 改成
`AUTO_INCREMENT`；之后新注册的账号继续往后排，改名不会改号。

## 工具脚本

| 脚本 | 用途 |
| --- | --- |
| `scripts/patch_client.py` | 给 Android APK 换服务端地址与 AES 密钥 |
| `scripts/patch_ipa.py` | 给已解密的 iOS IPA 打同样的补丁 |
| `scripts/patch_loose_files.py` | 直接改 `global-metadata.dat` + `libil2cpp.so` |
| `scripts/prepare_hotassets.py` | 把手机里的 `assetpacks` 整理成热更资源树 |
| `scripts/migrate_uid_registration_order.sql` | UID 改成全服注册顺序 |
| `scripts/test_client_protocol.js` | 端到端冒烟测试：注册 / 登录 / 加密请求 / 热更 / 对战 WS |
| `scripts/process_songs_data.js` | 处理 SongMeta + wiki 数据，生成 `songs.json` |
| `scripts/pull_ranks_data.js`、`scripts/pull_purchases_data.js` | 带官服账号 token 拉取排位 / 商店数据并转成本服的 JSON |
| `scripts/scrape_assets.js` | 抓取官服热更资源 |

协议测试需要 Node.js 18+，默认连本机：

```bash
TEST_API=http://127.0.0.1:3000 \
TEST_BATTLE=http://127.0.0.1:3002 \
TEST_API_KEY=paradigmapikey00 \
TEST_BATTLE_KEY=paradigmbattle00 \
node scripts/test_client_protocol.js
```

注册那一步要求服务端 `GAME_REGISTRATION_ENABLED=true`；保持默认值时脚本只测登录。

## 已知限制

- 客户端内注册默认关闭，账号请走管理 API 创建，或临时打开
  `GAME_REGISTRATION_ENABLED`
- `gift_code`、`main05_event`、`maimaipass_event` 目前返回占位响应，不会发奖
- 补丁脚本只针对 4.12.1 客户端，其它版本的偏移不保证
- 明文 `http://` 的 iOS 客户端依赖补丁里的 ATS 例外，未重签的 IPA 装不上

## 故障排查

| 现象 | 原因 |
| --- | --- |
| `invalid configuration: JWT_SECRET must be set` | `.env` 没填 JWT_SECRET，或没在 `.env` 所在目录启动 |
| `AES_KEY invalid: AES key must be exactly 16 bytes` | 密钥不是 16 字节 |
| `failed to connect to MySQL` / `Access denied` | 账号密码不对，或没有建库权限；可先手动建库再启动 |
| 客户端提示网络错误 | `--api-base` / `--battle-base` 少了协议或端口，或 AES 密钥与服务端不一致 |
| 登录后数据为空 | 检查 `MYSQL_DATABASE` 是否指向了正确的库 |
| 热更 404 | `ASSETS_DIR` 下没有 `<platform>/...`，或 `HOTASSETS_ORIGIN` 指向了错误目录 |
| Rating 不对 | 重启一次让后台重算；确认 `data/songs.json` 是最新的 |

## 许可

AGPL-3.0，见 [LICENSE](LICENSE)。