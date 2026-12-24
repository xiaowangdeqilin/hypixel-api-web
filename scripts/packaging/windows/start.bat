@echo off
setlocal
REM Hypixel 数据终端 —— Windows 双击一键安装并启动
if "%PORT%"=="" set "PORT=8080"
echo 正在启动 Hypixel 数据终端，端口 %PORT% ...
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1" -Port %PORT%
if errorlevel 1 (
    echo.
    echo 启动失败，请查看上方错误信息。
    pause
)
endlocal
