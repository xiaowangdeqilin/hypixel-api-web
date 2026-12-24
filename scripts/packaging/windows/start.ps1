param(
    [int]$Port = 8080
)

# 免安装直接启动（从解压后的安装包根目录执行）
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$appDir = Join-Path $here 'app'
if (-not (Test-Path -LiteralPath $appDir -PathType Container)) { $appDir = $here }

if ($Port -lt 1 -or $Port -gt 65535) { throw "无效端口: $Port" }

$python = Get-Command python -ErrorAction SilentlyContinue
if (-not $python) { $python = Get-Command py -ErrorAction SilentlyContinue }
if ($python) {
    Write-Host "Hypixel 数据终端: http://127.0.0.1:$Port/"
    Start-Process "http://127.0.0.1:$Port/"
    Push-Location $appDir
    try {
        & $python.Source -m http.server $Port --bind 127.0.0.1
    } finally {
        Pop-Location
    }
    exit 0
}

$server = Join-Path $here 'server.ps1'
if (-not (Test-Path -LiteralPath $server)) { $server = Join-Path $appDir 'server.ps1' }
& $server -Root $appDir -Port $Port -OpenBrowser
