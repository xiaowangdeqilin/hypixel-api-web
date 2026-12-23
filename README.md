# Hypixel / SkyBlock 玩家数据查询

一个完全由 Rust 编译为 WebAssembly 驱动的 Hypixel 玩家数据查询前端，构建产物为纯静态站点，直接托管在 GitHub Pages 上，无需后端服务器。

## 项目简介与特性

- **完全 Rust → WebAssembly**：核心数据模型、等级曲线、统计与解析逻辑位于 `crates/hypixel-core`，界面由 `crates/web`（Yew）实现，最终编译为 wasm 在浏览器中运行。
- **纯静态部署**：`wasm-pack` 输出的产物与静态资源统一提交到 `docs/`，由 GitHub Pages 从 `main` 分支的 `/docs` 目录发布；无服务端、无数据库、无构建托管依赖。
- **零密钥上传的隐私架构**：API Key 只保存在用户自己的浏览器中，请求由浏览器直接发往 `api.hypixel.net`。
- **完整查询场景**：玩家总览、SkyBlock 分区详情、公会信息、市场（Bazaar / Auction House）行情与服务器状态。

## 隐私说明

**你的 Hypixel API Key 只属于你，也只留在你的浏览器里。**

- 密钥仅保存在浏览器本地的 `sessionStorage` / `localStorage` 中，可随时清除。
- 不会上传到本项目仓库、不会写入任何日志、不会经过任何第三方服务器或中转代理。
- 所有 API 请求均由浏览器直接发往 `https://api.hypixel.net`，密钥只随请求发送给 Hypixel 官方。
- 项目源码与 CI 构建脚本均不包含任何真实密钥；`scripts/build.sh` 会在构建时扫描 `crates/` 与 `docs/`，发现疑似密钥泄露即中止构建。

### 如何获取 Hypixel API Key

1. 登录 [hypixel.net](https://hypixel.net/)，进入 **Settings**（账户设置）。
2. 打开 **API Settings**（API 设置）。
3. 点击 **Create API Key** 生成密钥，并妥善复制保存。
4. 在本站页面的 API Key 输入框中粘贴即可开始查询；请勿将密钥分享给他人或提交到公开仓库。

> 若怀疑密钥泄露，可在 Hypixel API Settings 中删除旧 Key 并重新创建。

## 本地构建与运行

前置条件：Rust（建议通过 [rustup](https://rustup.rs) 安装）、`wasm-pack`、Python 3（用于本地静态服务器）。

```bash
# 1. 添加 WebAssembly 编译目标
rustup target add wasm32-unknown-unknown

# 2. 安装 wasm-pack
cargo install wasm-pack

# 3. 运行测试、构建 WASM、复制静态资源并做敏感信息扫描
bash scripts/build.sh

# 4. 启动本地静态服务器（勿直接用 file:// 打开，ES Module 需要 HTTP 服务）
python3 -m http.server 8000 -d docs
```

随后在浏览器打开 `http://localhost:8000`。

构建脚本 `scripts/build.sh` 依次完成：工具链与目标检查 → `cargo test --workspace` → `wasm-pack build crates/web --target web --release --out-dir ../../docs/pkg` → 复制 `index.html` / `style.css` 到 `docs/` → 生成 `docs/.nojekyll` → 敏感信息扫描 → 打印产物大小。

## GitHub Pages 部署

本仓库已配置 GitHub Actions 工作流 `.github/workflows/deploy.yml`：推送到 `main` 分支或手动触发 `workflow_dispatch` 时，自动安装 Rust / wasm32 target / wasm-pack、运行 `bash scripts/build.sh`，并通过 `actions/upload-pages-artifact@v3` 与 `actions/deploy-pages@v4` 部署 `docs/`。

首次启用 Pages 时，请在仓库完成以下设置：

1. 进入 **Settings → Pages**。
2. 在 **Build and deployment** 中选择 **Deploy from a branch**。
3. 分支选择 **main**，目录选择 **/docs**，点击 **Save**。
4. 等待部署完成，站点地址为 `https://xiaowangdeqilin.github.io/hypixel-api-web/`。

> `docs/` 是发布目录，必须纳入版本控制，请勿在 `.gitignore` 中忽略它。

## 功能清单

| 模块 | 说明 |
| --- | --- |
| 玩家查询 | 按用户名或 UUID 查询玩家信息、游戏时长、等级、在线状态与主要小游戏统计 |
| SkyBlock 分区 | 玩家资料、技能与 Collections、宠物、装备、背包、净资产与 Profile 切换 |
| 公会查询 | 公会名称、等级、成员列表、经验与公会统计 |
| 市场行情 | Bazaar 商品买卖价与成交量、Auction House 拍卖概览 |
| 服务器状态 | Hypixel 各模式在线人数与服务器运行状态 |
| 本地密钥管理 | 浏览器本地保存 / 清除 API Key，支持会话级或持久保存 |

## 快捷键

| 快捷键 | 功能 |
| --- | --- |
| `/` 或 `Ctrl/Cmd + K` | 聚焦查询输入框 |
| `Enter` | 提交当前查询 |
| `Esc` | 清空输入 / 关闭当前弹层 |
| `1` – `5` | 切换玩家、SkyBlock、公会、市场、服务器状态标签页 |

> 具体可用快捷键以页面内提示为准。

## 数据来源与致谢

- 数据来自 [Hypixel Public API](https://api.hypixel.net/)（需自备 API Key，并遵守 Hypixel API 使用条款与速率限制）。
- 产品形态参考 [SkyCrypt](https://sky.shiiyu.moe/) 与 [EliteAPI](https://eliteapi.dev/) 等优秀社区工具，感谢它们对 Hypixel 玩家数据生态的贡献。
- 技术栈：Rust、Yew、wasm-bindgen、wasm-pack、WebAssembly、GitHub Pages。

## 免责声明

本项目为**非官方社区项目**，与 Hypixel Studios / Hypixel Network 无任何隶属、背书或合作关系。使用本项目产生的 API 请求频率、账号数据访问与密钥保管风险由用户自行承担；请勿将 API Key 泄露给第三方。

## 许可证

MIT License，详见 `Cargo.toml` 中的许可证声明。
