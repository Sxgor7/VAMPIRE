<#
.SYNOPSIS
Installs the built VAMPIRE Suite (54 WebAssembly plugins, External Helper,
Dockable ScriptUI Panel, and 10 .ecpreset files) cleanly into EffectCraft's
user directories without modifying prefs.json or unrelated files.
#>
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
$AppDataEc = Join-Path $env:APPDATA "EffectCraft"
$PluginsDir = Join-Path $AppDataEc "Plug-ins"
$ScriptUiDir = Join-Path $AppDataEc "Scripts\ScriptUI Panels"
$HelpersDir = Join-Path $AppDataEc "helpers"
$PresetsDest = "D:\EFFECTCRAFT PRESETS\VAMPIRE"

$WasmBuildDir = Join-Path $Root "plugins\wasm\target\wasm32-unknown-unknown\release"
$HelperBin = Join-Path $Root "target\x86_64-pc-windows-gnu\release\vampire-helper.exe"
$JsxSrc = Join-Path $Root "integrations\scriptui\VAMPIRE.jsx"
$EcPresetsSrc = Join-Path $Root "presets\ecpresets"

New-Item -ItemType Directory -Force -Path $PluginsDir, $ScriptUiDir, $HelpersDir, $PresetsDest | Out-Null

# 1. Install all 54 WASM plugins at top-level of Plug-ins/
$wasms = Get-ChildItem -Path $WasmBuildDir -Filter "vampire_*.wasm"
if ($wasms.Count -lt 54) {
    throw "Expected 54 built vampire_*.wasm plugins in $WasmBuildDir, found $($wasms.Count)."
}
foreach ($w in $wasms) {
    Copy-Item -Force -Path $w.FullName -Destination (Join-Path $PluginsDir $w.Name)
}

# 2. Install External Effect Helper
Copy-Item -Force -Path $HelperBin -Destination (Join-Path $HelpersDir "effectcraft-helper-vampire.exe")

# 3. Install ScriptUI Panel
Copy-Item -Force -Path $JsxSrc -Destination (Join-Path $ScriptUiDir "VAMPIRE.jsx")

# 4. Install 10 editable .ecpreset v4 files
$presets = Get-ChildItem -Path $EcPresetsSrc -Filter "*.ecpreset"
foreach ($p in $presets) {
    Copy-Item -Force -Path $p.FullName -Destination (Join-Path $PresetsDest $p.Name)
}

Write-Host "Installed $($wasms.Count) VAMPIRE .wasm plugins -> $PluginsDir"
Write-Host "Installed helper -> $(Join-Path $HelpersDir 'effectcraft-helper-vampire.exe')"
Write-Host "Installed ScriptUI Panel -> $(Join-Path $ScriptUiDir 'VAMPIRE.jsx')"
Write-Host "Installed $($presets.Count) .ecpreset v4 presets -> $PresetsDest"
