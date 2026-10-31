# Paradigm: Reboot 4.12.1 私服部署说明

## 域名与端口映射

客户端已经按下面的公网地址打包，默认走 **443 / TLS**，所以需要在反向代理上做映射：

| 本机端口 | 用途 | 对外域名 |
|---|---|---|
| 3000 | 游戏 API（`/user`、`/server`） | `api.paradigm.arcaxa.xin` |
| 3001 | 管理 API（`/songs`、`/users`、`/plays`），客户端不用 | 可选：`admin.paradigm.arcaxa.xin` 或只在本机访问 |
| 3002 | 对战 HTTP + WebSocket（`/battle_ws`） | `battle.paradigm.arcaxa.xin` |

反向代理示例（Nginx）：

```nginx
server {
    listen 443 ssl http2;
    server_name api.paradigm.arcaxa.xin;
    # ssl_certificate ...;

    location / {
        proxy_pass http://127.0.0.1:3000;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }
}

server {
    listen 443 ssl http2;
    server_name battle.paradigm.arcaxa.xin;
    # ssl_certificate ...;

    location / {
        proxy_pass http://127.0.0.1:3002;
        proxy_http_version 1.1;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }
}
```

如果不用反向代理、直接把 `3000`/`3002` 暴露出去，客户端里的 URL 就必须带端口
（`https://api...:3000`、`https://battle...:3002`），需要重新跑补丁脚本；当前签名包是按 443 打的。

## 客户端包

- HTTPS 签名包：`C:\Users\Rico_\Desktop\范式起源\signed\Paradigm_Reboot_4.12.1_arcaxa-aligned-signed.apk`
  - SHA-256：`aa3711a7ed5d45fb12641ef246b798c27598eee58f5971ee5f25bcd5a2b2a07f`
- HTTP 签名包（不带端口）：`C:\Users\Rico_\Desktop\范式起源\signed\Paradigm_Reboot_4.12.1_http-aligned-signed.apk`
  - SHA-256：`b70b4eee72c4a9673cdb3bad4b9a781c10203a69cb9556b470cea075ef8144c8`
  - 使用 HTTP 包时，服务端 `.env` 必须设 `PUBLIC_API_BASE=http://api.paradigm.arcaxa.xin`，
    并让 80 端口反代到 3000/3002，且不要强制 301 到 HTTPS。
- 包名：`com.tunergames.paradigm`；versionName `4.12.1`
- keystore：`范式起源/tools/paradigm.keystore`，alias `paradigm`，密码 `paradigmpass`
- API key：`paradigmapikey00`；对战 key：`paradigmbattle00`

安装（签名和官服不同，必须先卸载原版，会清本地数据）：

```bash
adb uninstall com.tunergames.paradigm
adb install "C:/Users/Rico_/Desktop/范式起源/signed/Paradigm_Reboot_4.12.1_arcaxa-aligned-signed.apk"
```

### 重新打包

```bash
cd "C:/Users/Rico_/Desktop/git仓库/paradigm-reboot-server"
python scripts/patch_client.py \
  --input "C:/Users/Rico_/Desktop/范式起源/Paradigm_ Reboot_4.12.1_apks.apk" \
  --output "C:/Users/Rico_/Desktop/范式起源/Paradigm_Reboot_4.12.1_arcaxa.apk" \
  --api-base https://api.paradigm.arcaxa.xin \
  --battle-base https://battle.paradigm.arcaxa.xin \
  --api-key paradigmapikey00

cd "C:/Users/Rico_/Desktop/范式起源"
java -jar tools/uber-apk-signer.jar --allowResign \
  -a "Paradigm_Reboot_4.12.1_arcaxa.apk" -o signed \
  --ks tools/paradigm.keystore --ksAlias paradigm \
  --ksPass paradigmpass --ksKeyPass paradigmpass
```

客户端改动：替换国际服/国服 API、对战 HTTP、`battle_ws`、`global.json` 地址；
把 `NetworkUtils.key` 改为 `paradigmapikey00`；把 `SendTgServerEncrypted` 中两处
`OTP.Get` 调用 NOP。原版 OTP 混淆后的固定 key 是 `Paradigm9537c1fa`，用
`--keep-otp` 重新打包时服务端应改用这个值。

## 服务端配置

`.env` 已切换为 MySQL 8.0 + Resend：

```env
HOST=0.0.0.0
PORT=3000
API_PORT=3001
BATTLE_PORT=3002
AES_KEY=paradigmapikey00
BATTLE_AES_KEY=paradigmbattle00
TRUST_PROXY=true
API_KEY=<随机>
JWT_SECRET=<随机>

MYSQL_HOST=127.0.0.1
MYSQL_PORT=3306
MYSQL_USER=root
MYSQL_PASSWORD=
MYSQL_DATABASE=paradih
MYSQL_CONNECTION_LIMIT=10

RESEND_API_KEY=
RESEND_FROM=Paradih <no-reply@paradigm.arcaxa.xin>
MAIL_DEBUG=false

PUBLIC_API_BASE=http://api.paradigm.arcaxa.xin
HOTASSETS_ORIGIN=
```

- MySQL 8.0：服务端启动时会自动建库/建表（`schema.sql` 也提供了手动脚本）。
  MySQL 用户需要有 `CREATE DATABASE` 权限；如果没有，先手动执行 `schema.sql` 并授权。
- 没有做 Mongo → MySQL 的数据迁移；新库从空账号开始。
- Resend：填 `RESEND_API_KEY`，`RESEND_FROM` 必须是 Resend 已验证域名下的发件地址。
  `RESEND_API_KEY` 为空或 `MAIL_DEBUG=true` 时不会真发邮件，验证码会打印在服务端控制台，
  并在 `send_code` 响应里带 `debugCode`，方便注册。
- `TRUST_PROXY=true` 是给 Nginx/Cloudflare 用的；`PUBLIC_API_BASE` 决定热更 catalog/sign
  返回的 URL 域名。

## 热更文件放其它服务器

客户端只访问 `api.paradigm.arcaxa.xin`。API 会把热更请求反向代理到你配置的
`HOTASSETS_ORIGIN`，所以热更文件可以放在任意静态文件服务器：

1. 从手机数据目录准备热更文件：

   ```bash
   python scripts/prepare_hotassets.py \
     --source "C:/Users/Rico_/Desktop/范式起源/com.tunergames.paradigm/files/assetpacks" \
     --out "C:/Users/Rico_/Desktop/范式起源/hotassets"
   ```

   脚本会生成：

   ```text
   hotassets/
     catalog/android/catalog.json
     catalog/android/catalog_checksum.json
     catalog/ios/catalog.json
     catalog/ios/catalog_checksum.json
     assets/android/<bundle 相对路径>
     assets/ios/<bundle 相对路径>
     manifest.json
   ```

   默认用 NTFS hardlink，不额外占空间；跨盘请加 `--copy`。

2. 把 `hotassets/` 上传到静态服务器根目录，例如 `https://files.paradigm.arcaxa.xin/`。
3. 服务端 `.env` 设置：

   ```env
   HOTASSETS_ORIGIN=https://files.paradigm.arcaxa.xin
   ```

4. 客户端请求路径会保持为：

   ```text
   https://api.paradigm.arcaxa.xin/server/hotassets/download_catalog/android
   https://api.paradigm.arcaxa.xin/server/hotassets/download_catalog_checksum/android
   https://api.paradigm.arcaxa.xin/server/hotassets/download_asset/android/<bundle 路径>
   ```

   API 内部代理到 `HOTASSETS_ORIGIN` 的 `/catalog/...` 和 `/assets/...`，并转发 Range，
   静态服务器需要支持 Range（Nginx 默认支持）。

5. catalog 版本是 **174**（`catalog_D174.json`）；服务端 `data/catalog/metadata.json`
   已改为 `{"version": 174}`。如果换成别的 catalog，请同步改这里。

如果 `HOTASSETS_ORIGIN` 留空，API 会使用本机 `data/catalog` 和 `assets/` 目录；
当前只放了 catalog，没有把 2.9GB bundle 复制进仓库，所以推荐用外部服务器。

## 手机数据目录说明

`C:\Users\Rico_\Desktop\范式起源\com.tunergames.paradigm` 对应手机上的
`/storage/emulated/0/Android/data/com.tunergames.paradigm/`。真正属于热更的是：

- `files/assetpacks/catalog_D174.json`：完整 Addressables catalog
- `files/assetpacks/postdownloadpack_assets_*/*.bundle`：资源包

`cache/`（日志、vulkan 缓存）、`files/il2cpp/unity.ver` 是设备本地文件，不需要上传。
`prepare_hotassets.py` 会自动完成上面的目录转换和 CRC32 校验表生成。

## 启动

```bash
cd "C:/Users/Rico_/Desktop/git仓库/paradigm-reboot-server"
npm install
npm run build
npm run start
```

本次改动按要求没有跑端到端测试；只做了 TypeScript 构建、APK 重打包/签名和热更目录生成。
4.12.1 的一些可选接口（如 `play/upload_multi_result`、部分商店/活动接口）仍可能 404，
核心登录、单机成绩和对战握手路由已保留。

## 部署注意：不要跨系统复制 node_modules

Windows 上安装好的 `node_modules` 不能直接上传到 Linux，原生 `.node` 文件会报
`invalid ELF header`。密码哈希已改用纯 JS 的 `bcryptjs`，在服务器上这样重装即可：

```bash
cd /www/wwwroot/网站/paradigm
rm -rf node_modules
npm install
npm run build
npm run start
```

如果服务器上还残留 `node_modules/bcrypt`，说明 `package.json`/`package-lock.json`
没有同步到最新版本；确认依赖里只有 `bcryptjs`，不要再安装 `bcrypt`。
