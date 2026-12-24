#!/usr/bin/env bash
# Hypixel 数据终端 —— macOS 双击一键安装并启动
set -euo pipefail
cd "$(dirname "$0")"
if command -v xattr >/dev/null 2>&1; then
    xattr -d com.apple.quarantine install.sh start.sh start.command 2>/dev/null || true
fi
trap 'echo ""; read -r -p "按回车关闭窗口..." _ || true' EXIT
exec ./install.sh "$@"
