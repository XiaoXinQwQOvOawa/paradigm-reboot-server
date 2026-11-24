/**
 * HTML returned for `GET /` on the public-facing instances (game API on
 * `PORT`, battle server on `BATTLE_PORT`).
 *
 * Browsers opening the server root get a friendly page instead of Fastify's
 * default "Route GET:/ not found" JSON. The game client never requests `/`,
 * so this route is purely for humans.
 */
export const ROOT_PAGE_HTML = `<!DOCTYPE html>
<html lang="zh-CN">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>404 - 页面找不到了喵～</title>
  <style>
    * {
      margin: 0;
      padding: 0;
      box-sizing: border-box;
    }

    body {
      min-height: 100vh;
      display: flex;
      justify-content: center;
      align-items: center;
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif;
      background-image: url('https://t.alcy.cc/moez');
      background-size: cover;
      background-position: center;
      background-repeat: no-repeat;
      background-attachment: fixed;
    }

    .card {
      background: rgba(255, 255, 255, 0.75);
      backdrop-filter: blur(12px);
      -webkit-backdrop-filter: blur(12px);
      border-radius: 20px;
      padding: 40px 50px;
      text-align: center;
      box-shadow: 0 10px 30px rgba(0, 0, 0, 0.15);
      max-width: 420px;
      margin: 20px;
      border: 1px solid rgba(255, 255, 255, 0.5);
    }

    .error-code {
      font-size: 88px;
      font-weight: 800;
      line-height: 1;
      color: #ff6b81;
      text-shadow: 2px 2px 8px rgba(255, 107, 129, 0.3);
      margin-bottom: 12px;
    }

    .error-title {
      font-size: 20px;
      font-weight: 600;
      color: #333333;
      margin-bottom: 8px;
    }

    .error-desc {
      font-size: 14px;
      color: #666666;
      margin-bottom: 28px;
    }

    .back-btn {
      display: inline-block;
      text-decoration: none;
      padding: 12px 32px;
      background-color: #ff6b81;
      color: #ffffff;
      font-size: 15px;
      font-weight: 600;
      border-radius: 25px;
      transition: all 0.25s ease;
      box-shadow: 0 4px 14px rgba(255, 107, 129, 0.4);
    }

    .back-btn:hover {
      background-color: #ff4757;
      transform: translateY(-2px);
      box-shadow: 0 6px 20px rgba(255, 71, 87, 0.5);
    }
  </style>
</head>
<body>
  <div class="card">
    <div class="error-code">404</div>
    <div class="error-title">页面迷路啦喵～</div>
    <div class="error-desc">泥想找的页面好像偷偷溜走不见了喵～</div>
    <a href="/" class="back-btn">更换壁纸喵～</a>
  </div>
</body>
</html>
`;
