param(
    [Parameter(Mandatory = $true)][string]$Root,
    [int]$Port = 8080,
    [switch]$OpenBrowser
)

# Zero-dependency static file server for Windows (PowerShell 5.1+ / .NET HttpListener).
# Serves WebAssembly with the correct application/wasm MIME type.
$ErrorActionPreference = 'Stop'
$rootFull = [System.IO.Path]::GetFullPath($Root).TrimEnd('\')

$listener = New-Object System.Net.HttpListener
$listener.Prefixes.Add("http://127.0.0.1:$Port/")
$listener.Start()

$mime = @{
    '.html' = 'text/html; charset=utf-8'
    '.js'   = 'text/javascript; charset=utf-8'
    '.css'  = 'text/css; charset=utf-8'
    '.wasm' = 'application/wasm'
    '.json' = 'application/json; charset=utf-8'
    '.svg'  = 'image/svg+xml'
    '.png'  = 'image/png'
    '.ico'  = 'image/x-icon'
    '.txt'  = 'text/plain; charset=utf-8'
}

Write-Host "Hypixel 数据终端: http://127.0.0.1:$Port/"
Write-Host "按 Ctrl+C 停止服务"
if ($OpenBrowser) { Start-Process "http://127.0.0.1:$Port/" }

try {
    while ($listener.IsListening) {
        $ctx = $listener.GetContext()
        try {
            $rel = [System.Uri]::UnescapeDataString($ctx.Request.Url.AbsolutePath.TrimStart('/'))
            if ([string]::IsNullOrEmpty($rel)) { $rel = 'index.html' }
            $candidate = [System.IO.Path]::GetFullPath((Join-Path $rootFull $rel))
            $inside = $candidate.StartsWith($rootFull + '\', [System.StringComparison]::OrdinalIgnoreCase)
            if (-not $inside) {
                $ctx.Response.StatusCode = 403
            } elseif (Test-Path -LiteralPath $candidate -PathType Leaf) {
                $ext = [System.IO.Path]::GetExtension($candidate).ToLowerInvariant()
                $contentType = if ($mime.ContainsKey($ext)) { $mime[$ext] } else { 'application/octet-stream' }
                $bytes = [System.IO.File]::ReadAllBytes($candidate)
                $ctx.Response.ContentType = $contentType
                $ctx.Response.ContentLength64 = $bytes.Length
                if ($ctx.Request.HttpMethod -ne 'HEAD') {
                    $ctx.Response.OutputStream.Write($bytes, 0, $bytes.Length)
                }
            } else {
                $ctx.Response.StatusCode = 404
            }
        } catch {
            try { $ctx.Response.StatusCode = 500 } catch { }
        } finally {
            try { $ctx.Response.Close() } catch { }
        }
    }
} finally {
    $listener.Stop()
    $listener.Close()
}
