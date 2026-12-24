param(
    [string]$OutputDir = ''
)

# 生成 Windows 平台专属一键安装包
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path))
if (-not $OutputDir) { $OutputDir = Join-Path $root 'dist' }
$artifact = 'hypixel-api-web-windows-x64'
$src = Join-Path $root 'scripts\packaging'

foreach ($required in @('docs\index.html', 'docs\style.css', 'docs\pkg\web_bg.wasm', 'docs\pkg\web.js', 'LICENSE')) {
    if (-not (Test-Path -LiteralPath (Join-Path $root $required))) {
        throw "缺少构建产物 $required，请先运行 bash scripts/build.sh"
    }
}

$stage = Join-Path ([System.IO.Path]::GetTempPath()) ("haw-pack-" + [Guid]::NewGuid().ToString('N'))
$pkgDir = Join-Path $stage $artifact
New-Item -ItemType Directory -Force -Path (Join-Path $pkgDir 'app') | Out-Null
try {
    Copy-Item -Path (Join-Path $root 'docs\*') -Destination (Join-Path $pkgDir 'app') -Recurse -Force
    # 包含 docs 中的隐藏文件（如 .nojekyll）
    $nojekyll = Join-Path $root 'docs\.nojekyll'
    if (Test-Path -LiteralPath $nojekyll) {
        Copy-Item -LiteralPath $nojekyll -Destination (Join-Path $pkgDir 'app\.nojekyll') -Force
    }
    Get-ChildItem -Path (Join-Path $src 'windows') -File | ForEach-Object {
        Copy-Item -LiteralPath $_.FullName -Destination $pkgDir -Force
    }
    Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination $pkgDir -Force

    New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null
    $zip = Join-Path $OutputDir "$artifact.zip"
    if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    # includeBaseDirectory = $true: 与 Linux/macOS 包一致，zip 内含顶层目录
    [System.IO.Compression.ZipFile]::CreateFromDirectory($pkgDir, $zip, [System.IO.Compression.CompressionLevel]::Optimal, $true)

    Write-Host "==> 已生成 Windows 安装包"
    Get-Item -LiteralPath $zip | Select-Object FullName, Length
    Write-Host '=== 文件清单 ==='
    Get-ChildItem -Path $pkgDir -Recurse -File | ForEach-Object {
        $_.FullName.Substring($stage.Length + 1)
    }
    Write-Host '=== SHA256 ==='
    (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
}
