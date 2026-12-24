#!/usr/bin/env bash
# 为 Linux / macOS 生成平台专属一键安装包（zip + tar.gz）
# 用法: bash scripts/packaging/package.sh <linux|macos> [output_dir]
set -euo pipefail

PLATFORM="${1:-}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT_DIR="${2:-$ROOT/dist}"
SRC="$ROOT/scripts/packaging"

case "$PLATFORM" in
    linux)  ARTIFACT="hypixel-api-web-linux-x64" ;;
    macos)  ARTIFACT="hypixel-api-web-macos-universal" ;;
    *)      echo "用法: bash scripts/packaging/package.sh <linux|macos> [output_dir]" >&2; exit 2 ;;
esac

for required in docs/index.html docs/style.css docs/pkg/web_bg.wasm docs/pkg/web.js LICENSE; do
    if [ ! -f "$ROOT/$required" ]; then
        echo "错误：缺少构建产物 $required，请先运行 bash scripts/build.sh" >&2
        exit 1
    fi
done

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
PKG_DIR="$STAGE/$ARTIFACT"
mkdir -p "$PKG_DIR/app"
cp -R "$ROOT/docs/." "$PKG_DIR/app/"
cp "$SRC/common/server.mjs" "$PKG_DIR/server.mjs"
cp "$SRC/$PLATFORM/"* "$PKG_DIR/"
cp "$ROOT/LICENSE" "$PKG_DIR/LICENSE"
chmod +x "$PKG_DIR"/*.sh "$PKG_DIR"/*.command 2>/dev/null || true

mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
ZIP="$OUT_DIR/$ARTIFACT.zip"
TAR="$OUT_DIR/$ARTIFACT.tar.gz"
rm -f "$ZIP" "$TAR"

(cd "$STAGE" && zip -q -r "$ZIP" "$ARTIFACT")
(cd "$STAGE" && tar -czf "$TAR" "$ARTIFACT")

echo "==> 已生成 $PLATFORM 安装包"
ls -lh "$ZIP" "$TAR"
echo "=== 文件清单 ==="
(cd "$STAGE" && find "$ARTIFACT" -maxdepth 2 -type f | sort)
echo "=== SHA256 ==="
if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$ZIP" "$TAR"
else
    shasum -a 256 "$ZIP" "$TAR"
fi
