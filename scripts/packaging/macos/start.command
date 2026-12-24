#!/usr/bin/env bash
# Hypixel 数据终端 —— macOS 双击启动（Finder 中双击 .command 文件）
set -euo pipefail
cd "$(dirname "$0")"
trap 'echo ""; read -r -p "按回车关闭窗口..." _ || true' EXIT
exec ./start.sh
