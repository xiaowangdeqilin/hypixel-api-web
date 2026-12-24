@echo off
setlocal
REM Hypixel 数据终端 —— Windows 仅安装（不自动启动）
if "%PORT%"=="" set "PORT=8080"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1" -Port %PORT% -NoStart
if errorlevel 1 (
    echo.
    echo 安装失败，请查看上方错误信息。
    pause
) else (
    echo.
    echo 安装完成。双击 start.bat 启动，或运行 "%LOCALAPPDATA%\hypixel-api-web\start.ps1"。
    pause
)
endlocal
