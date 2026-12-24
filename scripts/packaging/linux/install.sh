#!/usr/bin/env bash
# Hypixel 数据终端 —— Linux 一键安装脚本
# 完全离线安装预编译的 Rust/WASM 静态站点，不联网、不收集任何数据。
set -euo pipefail

SETUP_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PREFIX="${HOME}/.local/share/hypixel-api-web"
PORT="${PORT:-8080}"
NO_START="${NO_START:-0}"
POSITIONAL=""

usage() {
    cat <<'EOF'
用法: ./install.sh [选项] [安装目录]

  --port <N>      本地服务端口（默认 8080，也可用 PORT 环境变量）
  --no-start      仅安装，不启动服务
  --prefix <DIR>  安装目录（默认 ~/.local/share/hypixel-api-web）
  -h, --help      显示帮助
EOF
}

while [ "$#" -gt 0 ]; do
    case "$1" in
        --port)     PORT="${2:-8080}"; shift 2 ;;
        --port=*)   PORT="${1#*=}"; shift ;;
        --no-start) NO_START=1; shift ;;
        --prefix)   PREFIX="${2:-$PREFIX}"; shift 2 ;;
        --prefix=*) PREFIX="${1#*=}"; shift ;;
        -h|--help)  usage; exit 0 ;;
        -*)         echo "未知选项: $1" >&2; usage >&2; exit 2 ;;
        *)          if [ -z "$POSITIONAL" ]; then PREFIX="$1"; POSITIONAL=1; fi; shift ;;
    esac
done

if ! [[ "$PORT" =~ ^[0-9]+$ ]] || [ "$PORT" -lt 1 ] || [ "$PORT" -gt 65535 ]; then
    echo "错误：无效端口 $PORT" >&2
    exit 2
fi

HAS_RUNTIME=0
for cmd in python3 python node php busybox; do
    if command -v "$cmd" >/dev/null 2>&1; then HAS_RUNTIME=1; break; fi
done
if [ "$HAS_RUNTIME" -eq 0 ]; then
    echo "错误：未找到可用的本地静态服务器运行时（python3 / node / php / busybox）。" >&2
    echo "请安装 Python 3 或 Node.js 后重试。" >&2
    exit 1
fi

echo "==> Hypixel 数据终端 · Linux 一键安装"
echo "    安装目录: $PREFIX"
echo "    服务端口: $PORT"

mkdir -p "$PREFIX"
cp -R "$SETUP_DIR/app/." "$PREFIX/"
cp "$SETUP_DIR/server.mjs" "$PREFIX/server.mjs"
cp "$SETUP_DIR/start.sh" "$PREFIX/start.sh"
cp "$SETUP_DIR/LICENSE" "$PREFIX/LICENSE"
cp "$SETUP_DIR/README.txt" "$PREFIX/README.txt"
chmod +x "$PREFIX/start.sh"

BIN_DIR="${HOME}/.local/bin"
if mkdir -p "$BIN_DIR" 2>/dev/null; then
    ln -sf "$PREFIX/start.sh" "$BIN_DIR/hypixel-api-web" 2>/dev/null || true
    echo "    已创建命令: hypixel-api-web（若提示未找到，请将 ~/.local/bin 加入 PATH）"
fi

echo "==> 安装完成"
echo "    隐私说明：API Key 仅由你在网页中输入，保存在浏览器本地，不会写入本目录或上传。"
echo "    获取 API Key: hypixel.net/settings -> API Settings"
echo "    卸载: rm -rf \"$PREFIX\" \"$BIN_DIR/hypixel-api-web\""

if [ "$NO_START" = "1" ]; then
    echo "    手动启动: PORT=$PORT \"$PREFIX/start.sh\""
    exit 0
fi

echo "==> 正在启动本地服务，浏览器打开 http://127.0.0.1:$PORT/ （Ctrl+C 停止）"
PORT="$PORT" exec "$PREFIX/start.sh"
