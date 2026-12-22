$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    cargo build --locked --release --target-dir target
    if ($LASTEXITCODE) {throw 'Cargo build failed'}
    New-Item -ItemType Directory -Force -Path dist | Out-Null
    Copy-Item -LiteralPath target\release\usb-ethernet.exe -Destination dist\setup.exe -Force
    (Get-FileHash dist\setup.exe).Hash.ToLowerInvariant() + '  setup.exe' | Set-Content -Encoding ascii dist\SHA256SUMS.txt
} finally {
    Pop-Location
}
