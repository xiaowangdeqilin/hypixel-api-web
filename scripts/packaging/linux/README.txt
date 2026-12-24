Hypixel 数据终端 / SkyBlock 观测站 —— Linux 安装包
====================================================

100% Rust (Yew + WebAssembly) 编写的 Hypixel 玩家与 SkyBlock 数据查询站点。
本包内含预编译产物，完全离线安装，不联网、不收集任何数据。

【一键安装并启动】
  ./install.sh                    安装到 ~/.local/share/hypixel-api-web 并启动
  ./install.sh --no-start         仅安装不启动
  ./install.sh --port 9000        自定义端口（也可用 PORT=9000）
  ./install.sh --prefix /opt/hypixel-api-web   自定义安装目录
  ./start.sh                      免安装直接预览

  安装后可用命令 hypixel-api-web 再次启动（需 ~/.local/bin 在 PATH 中）。
  本地服务运行时自动检测：python3 / python / node / php / busybox，
  其中 Node 兜底服务器 server.mjs 已正确设置 application/wasm MIME。
  浏览器打开 http://127.0.0.1:8080/ ，按 Ctrl+C 停止。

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
