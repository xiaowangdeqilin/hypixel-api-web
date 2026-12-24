#!/usr/bin/env bash
# Hypixel 数据终端 —— Linux 免安装直接启动
# 可在安装包根目录直接运行，也可在安装目录运行。
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP_DIR="$HERE/app"
if [ ! -d "$APP_DIR" ]; then
    APP_DIR="$HERE"
fi
PORT="${PORT:-8080}"
export PORT

echo "Hypixel 数据终端: http://127.0.0.1:$PORT/"
echo "按 Ctrl+C 停止服务"

if command -v python3 >/dev/null 2>&1; then
    exec bash -c 'cd "$1" && exec python3 -m http.server "$2" --bind 127.0.0.1' _ "$APP_DIR" "$PORT"
elif command -v python >/dev/null 2>&1; then
    exec bash -c 'cd "$1" && exec python -m http.server "$2" --bind 127.0.0.1' _ "$APP_DIR" "$PORT"
elif command -v node >/dev/null 2>&1 && [ -f "$HERE/server.mjs" ]; then
    exec node "$HERE/server.mjs" "$APP_DIR" "$PORT"
elif command -v php >/dev/null 2>&1; then
    exec php -S "127.0.0.1:$PORT" -t "$APP_DIR"
elif command -v busybox >/dev/null 2>&1; then
    exec busybox httpd -f -p "127.0.0.1:$PORT" -h "$APP_DIR"
else
    echo "错误：未找到 python3 / node / php / busybox，无法启动本地服务。" >&2
    exit 1
fi
