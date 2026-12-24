Hypixel 数据终端 / SkyBlock 观测站 —— Windows 安装包
======================================================

100% Rust (Yew + WebAssembly) 编写的 Hypixel 玩家与 SkyBlock 数据查询站点。
适用于 Windows 10 / 11 (x64)，无需安装 Rust、Python 或其他运行环境。
本包内含预编译产物，完全离线安装，不联网、不收集任何数据。

【一键使用】
  双击 start.bat             安装到 %LOCALAPPDATA%\hypixel-api-web 并启动
  双击 install.bat           仅安装（创建桌面快捷方式），不自动启动
  双击安装目录中的 start.bat 启动已安装版本
  start.ps1                  免安装直接启动本目录中的 app\

  自定义端口：set PORT=9000 后再双击 start.bat，或
    powershell -ExecutionPolicy Bypass -File install.ps1 -Port 9000
  浏览器打开 http://127.0.0.1:8080/ ，按 Ctrl+C 停止服务。

  运行逻辑：优先使用本机 Python 的 http.server；若未安装 Python，
  自动回退到内置 .NET HttpListener 静态服务器 server.ps1（已正确设置
  application/wasm MIME，无需任何第三方依赖）。

【若 SmartScreen 提示「Windows 已保护你的电脑」】
  选择「更多信息」->「仍要运行」。本包为开源未签名脚本，可先核对源码：
  https://github.com/xiaowangdeqilin/hypixel-api-web

【API Key（重要）】
  1. 登录 hypixel.net -> Settings -> API Settings -> Create API Key
  2. 在网页顶部输入框粘贴你的 Key
  3. Key 默认仅保存在本次浏览器会话 (sessionStorage)，勾选「记住我」才写入 localStorage
  4. Key 只作为 API-Key 请求头直接发送给 api.hypixel.net，不经任何第三方服务器，
     不写入本项目文件、不上传、不打包。

【功能】
  玩家总览 / SkyBlock（10 个子标签、档案切换、NBT 装备解码、估算净值）/
  公会 / 市场行情（Bazaar + 拍卖行）/ 服务器状态 / 双玩家对比。
  快捷键：/ 聚焦搜索，Enter 查询。

【在线版与源码】
  https://xiaowangdeqilin.github.io/hypixel-api-web/
  https://github.com/xiaowangdeqilin/hypixel-api-web
  MIT License，详见 LICENSE 文件。非官方项目，与 Hypixel Networks 无关联。
