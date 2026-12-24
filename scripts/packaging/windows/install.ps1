param(
    [int]$Port = 8080,
    [switch]$NoStart,
    [string]$InstallDir = ''
)

$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$target = if ($InstallDir) { $InstallDir } else { Join-Path $env:LOCALAPPDATA 'hypixel-api-web' }

if ($Port -lt 1 -or $Port -gt 65535) {
    throw "无效端口: $Port"
}

Write-Host '==> Hypixel 数据终端 · Windows 一键安装'
Write-Host "    安装目录: $target"
Write-Host "    服务端口: $Port"

New-Item -ItemType Directory -Force -Path $target | Out-Null
Copy-Item -Path (Join-Path $here 'app\*') -Destination $target -Recurse -Force
foreach ($file in @('server.ps1', 'start.ps1', 'start.bat', 'LICENSE', 'README.txt')) {
    $src = Join-Path $here $file
    if (Test-Path -LiteralPath $src) { Copy-Item -LiteralPath $src -Destination $target -Force }
}

# 创建桌面快捷方式（失败不影响安装）
try {
    $desktop = [Environment]::GetFolderPath('Desktop')
    if ($desktop) {
        $lnk = Join-Path $desktop 'Hypixel 数据终端.lnk'
        $ws = New-Object -ComObject WScript.Shell
        $sc = $ws.CreateShortcut($lnk)
        $sc.TargetPath = (Join-Path $target 'start.bat')
        $sc.WorkingDirectory = $target
        $sc.Description = '启动 Hypixel 数据终端（本地静态服务）'
        $sc.Save()
        Write-Host '    已创建桌面快捷方式: Hypixel 数据终端.lnk'
    }
} catch {
    Write-Host '    跳过桌面快捷方式创建（无桌面环境或权限受限）'
}

Write-Host '==> 安装完成'
Write-Host '    隐私说明：API Key 仅由你在网页中输入，保存在浏览器本地，不会写入本目录或上传。'
Write-Host '    获取 API Key: hypixel.net/settings -> API Settings'
Write-Host "    卸载: Remove-Item -Recurse -Force '$target'"

if ($NoStart) {
    Write-Host "    手动启动: 双击 start.bat 或运行 `"$target\start.ps1`""
    exit 0
}

$python = Get-Command python -ErrorAction SilentlyContinue
if (-not $python) { $python = Get-Command py -ErrorAction SilentlyContinue }
if ($python) {
    Write-Host "==> 正在启动本地服务，浏览器打开 http://127.0.0.1:$Port/ （Ctrl+C 停止）"
    Start-Process "http://127.0.0.1:$Port/"
    Push-Location $target
    try {
        & $python.Source -m http.server $Port --bind 127.0.0.1
    } finally {
        Pop-Location
    }
    exit 0
}

Write-Host '==> 未检测到 Python，使用内置 .NET 静态服务器（无需额外依赖）'
& (Join-Path $target 'server.ps1') -Root $target -Port $Port -OpenBrowser
