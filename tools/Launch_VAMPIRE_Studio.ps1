$ErrorActionPreference = "Stop"
$Server = Join-Path (Split-Path -Parent $PSScriptRoot) "studio\server.mjs"
Write-Host "Starting VAMPIRE Studio at http://127.0.0.1:4789 ..."
Start-Process "http://127.0.0.1:4789"
& node $Server
