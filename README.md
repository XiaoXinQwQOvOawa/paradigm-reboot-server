# Paradigm Reboot Server

《Paradigm: Reboot》的第三方服务端，Rust 实现，兼容 4.12.1 客户端。

## 功能

- 账号：邮箱验证码注册、密码登录、验证码登录、Token 刷新
- 游戏：成绩上传、Rating（B15/B35）、商店、货币兑换、排位、邮件、公告、存档、称号 / 背景、Paradigm Online
- 对战：HTTP 接口与 `/battle_ws` WebSocket，支持外部 linker
- 热更：目录 / 校验和 / 资源下载，支持 Range，可反代 CDN
- 管理：账号、歌曲、成绩查询，`X-Api-Key` 保护

## 前端

用户中心 / 网页前端：[paradigm-reboot-web](https://github.com/XiaoXinQwQOvOawa/paradigm-reboot-web)

## 环境要求

- Rust 1.80+
- MySQL 8.0
- Resend（可选，不填时验证码写日志）

## 启动

```bash
git clone https://github.com/XiaoXinQwQOvOawa/paradigm-reboot-server.git
cd paradigm-reboot-server
cp config.example.env .env
```

填写 `.env` 中的必填项：

| 变量 | 说明 |
| --- | --- |
| `JWT_SECRET` | JWT 签名密钥 |
| `AES_KEY` | 16 字节，游戏接口加密密钥 |
| `BATTLE_AES_KEY` | 16 字节，对战接口加密密钥 |
| `API_KEY` | 管理 API 的 `X-Api-Key` |
| `MYSQL_*` | 数据库连接 |

```bash
cargo run --release
```

启动时自动建库建表、读取 `data/`、在后台重算 Rating，并监听：

| 端口 | 用途 |
| --- | --- |
| 3000 | 游戏 API |
| 3001 | 管理 API |
| 3002 | 对战 HTTP / WebSocket |

客户端内注册默认关闭，用管理 API 建号：

```bash
curl -X POST http://127.0.0.1:3001/users/auth/register \
  -H "X-Api-Key: $API_KEY" \
  -H "Content-Type: application/json" \
  -d '{"email":"player@example.com","password":"passw0rd"}'
```

## 客户端补丁

需要 Python 3。

```bash
# Android
python scripts/patch_client.py --input game.apk --output patched.apk \
  --api-base http://IP:3000 --battle-base http://IP:3002 --api-key <AES_KEY>

# iOS
python scripts/patch_ipa.py --input decrypted.ipa --output patched.ipa \
  --api-base https://api.example.com --battle-base https://battle.example.com --api-key <AES_KEY>
```

APK 改完后需要 `zipalign` + `apksigner`；IPA 需要重新签名后才能安装。
只有 `global-metadata.dat` 和 `libil2cpp.so` 时用 `scripts/patch_loose_files.py`。

## 热更资源

目录与校验和放在 `data/catalog/`，资源放在 `ASSETS_DIR`（默认 `assets/`），由服务端
直接下发；设置 `HOTASSETS_ORIGIN` 后改从 CDN 拉取。

```bash
python scripts/prepare_hotassets.py --source "/path/to/assetpacks" --out ./hotassets
```

## 构建与部署

Windows 下运行 `build.bat`，用 zig 交叉编译出 `x86_64-unknown-linux-musl` 静态二进制，
产物在 `dist/`。上传后：

```bash
chmod +x paradigm-server
./paradigm-server
```

服务从当前目录读取 `.env`。管理 API 只监听内网或本机，不要暴露到公网。

## 数据库

服务启动时自动建表，`schema.sql` 供手动建库。旧库的 UID 要改成全服注册顺序时，备份
后执行：

```bash
mysql -h127.0.0.1 -u<user> -p paradigm < scripts/migrate_uid_registration_order.sql
```

## 许可

AGPL-3.0，见 [LICENSE](LICENSE)。本项目与 TunerGames 无关。