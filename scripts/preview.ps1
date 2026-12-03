param([switch]$Install)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
$viewer = Join-Path $cargoBin 'slint-viewer.exe'

if ($Install) {
    & (Join-Path $cargoBin 'cargo.exe') install slint-viewer --version 1.19.1 --locked --no-default-features --features backend-winit,renderer-software --target-dir (Join-Path $root 'target\slint-viewer-build')
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
if (-not (Test-Path $viewer)) {
    throw 'slint-viewer is missing. Run: powershell -ExecutionPolicy Bypass -File scripts/preview.ps1 -Install'
}

# UI specimen only: no application backend, downloads, installs, or process control.
& $viewer (Join-Path $root 'ui\ui_lib\slint\main.slint') --component AppWindow --backend winit-software --auto-reload --load-data (Join-Path $root 'ui\preview.json')
exit $LASTEXITCODE
