#!/usr/bin/env bash
# Hypixel / SkyBlock 玩家数据查询 —— 本地与 CI 共用的静态站点构建脚本
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

log() { printf '\n==> %s\n' "$*"; }
die() { printf '错误：%s\n' "$*" >&2; exit 1; }

log "检查 Rust 工具链与 wasm32 目标"
command -v cargo >/dev/null 2>&1 || die "未找到 cargo，请先安装 Rust：https://rustup.rs"
command -v rustc >/dev/null 2>&1 || die "未找到 rustc，请先安装 Rust：https://rustup.rs"
rustc --version
cargo --version

if ! command -v rustup >/dev/null 2>&1; then
    die "未找到 rustup，请通过 rustup 安装 Rust 并添加 wasm32-unknown-unknown 目标"
fi
if ! rustup target list --installed | grep -qx 'wasm32-unknown-unknown'; then
    die "缺少 wasm32-unknown-unknown 目标，请运行：rustup target add wasm32-unknown-unknown"
fi

if ! command -v wasm-pack >/dev/null 2>&1; then
    die "未找到 wasm-pack，请运行：cargo install wasm-pack"
fi
wasm-pack --version

log "运行工作区测试"
cargo test --workspace || die "测试失败，构建已中止"

log "构建 Yew / WebAssembly 前端"
wasm-pack build crates/web --target web --release --out-dir ../../docs/pkg

log "复制静态资源到 docs/"
cp crates/web/index.html docs/index.html
cp crates/web/style.css docs/style.css
# wasm-pack 可能在 pkg 目录生成 .gitignore（内容为 *），会导致 GitHub Pages 漏提交产物
rm -f docs/pkg/.gitignore
touch docs/.nojekyll

log "敏感信息扫描"
# 仅检测「密钥标识 + UUID」及 GitHub token 模式，避免误报正常玩家 UUID
UUID_RE='[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}'
UUID_LINE_RE="^${UUID_RE}$"
KEY_MARKER_RE='API-Key|api_key|apiKey|ghp_'
SECRET_VALUE_RE="${UUID_RE}|ghp_[A-Za-z0-9]{20,}"

if hits=$(grep -E -I -r -n -i -B 2 -A 2 -e "$KEY_MARKER_RE" crates docs); then
    if printf '%s\n' "$hits" | grep -E -q -i "$SECRET_VALUE_RE"; then
        printf '错误：crates/ 或 docs/ 中检测到疑似密钥泄露，构建已中止！\n' >&2
        printf '%s\n' "$hits" | grep -E -n -i -C 1 "$SECRET_VALUE_RE" >&2
        exit 1
    fi
fi

# docs/ 为公开的静态产物，禁止出现独立成行的明文 UUID 或 key=UUID 形式的明文密钥
if hits=$(grep -E -I -r -n -i -e "$UUID_LINE_RE" docs); then
    printf '错误：docs/ 中检测到独立成行的明文 UUID 密钥，构建已中止！\n' >&2
    printf '%s\n' "$hits" >&2
    exit 1
fi

if hits=$(grep -E -I -r -n -i \
    -e "(key|token|secret)[[:space:]]*[:=][[:space:]]*[\"']?${UUID_RE}" docs); then
    printf '错误：docs/ 中检测到明文 key 模式，构建已中止！\n' >&2
    printf '%s\n' "$hits" >&2
    exit 1
fi

log "构建完成，产物位于 docs/"
du -sh docs
find docs -type f -exec du -h {} + | sort -h
