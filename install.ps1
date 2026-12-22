$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
Add-Type -AssemblyName System.Windows.Forms
function Show-SetupMessage($message, $buttons, $icon) {
    [Windows.Forms.MessageBox]::Show($message, 'USB Ethernet Setup', $buttons, $icon)
}
function Get-Archive($url, $hash, $folder) {
    $file = Join-Path $stage ($folder + '.zip')
    $curl = Join-Path $env:SystemRoot 'System32\curl.exe'
    & $curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' --retry 2 --max-time 180 --output $file $url
    if ($LASTEXITCODE) {throw ('Download failed for ' + $folder + '. Check your internet connection.')}
    if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $hash) {throw ('Checksum failed for ' + $folder)}
    Expand-Archive -LiteralPath $file -DestinationPath (Join-Path $stage $folder)
}
$stage = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
$dest = Join-Path $env:LOCALAPPDATA 'UsbEthernetRs'
$desktop = [Environment]::GetFolderPath('DesktopDirectory')
$link = Join-Path $desktop 'USB Ethernet.lnk'
try {
    if ([int](Get-ItemPropertyValue 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion' CurrentBuildNumber) -lt 17763 -or ![Environment]::Is64BitOperatingSystem) {throw 'Use Windows 10 version 1809 or later, or Windows 11, on x64.'}
    if (Get-Process -Name 'usb-ethernet' -ErrorAction SilentlyContinue) {throw 'Close USB Ethernet before installing.'}
    $prompt = @(
        'Install USB Ethernet for this Windows account?'
        ''
        'Setup creates a desktop shortcut and downloads two packages.'
        'Google Android Platform Tools 37.0.4'
        'https://developer.android.com/studio/terms'
        'Gnirehtet 2.5.1 (Apache 2.0)'
        'https://github.com/Genymobile/gnirehtet'
        ''
        'Review the terms first. Choose Yes if you accept them.'
        'Opening the app installs Gnirehtet on your authorized Android device if missing.'
    ) -join [Environment]::NewLine
    if ((Show-SetupMessage $prompt YesNo Question) -ne 'Yes') {exit 2}
    New-Item -ItemType Directory -Path $stage | Out-Null
    Write-Host 'Downloading and checking Android Platform Tools...'
    Get-Archive 'https://dl.google.com/android/repository/platform-tools_r37.0.4-win.zip' '03970B47FA3FA4115287C1ED1A47226BBEE4D7AF467ABF42B31DDCDBAC02722A' 'android'
    Write-Host 'Downloading and checking Gnirehtet...'
    Get-Archive 'https://github.com/Genymobile/gnirehtet/releases/download/v2.5.1/gnirehtet-rust-win64-v2.5.1.zip' '7F5B1063E7895182AA60DEF1437E50363C3758144088DCD079037BB7C3C46A1C' 'relay'
    New-Item -ItemType Directory -Path $dest -Force | Out-Null
    foreach ($name in 'adb.exe','AdbWinApi.dll','AdbWinUsbApi.dll','NOTICE.txt') {
        $source = Join-Path $stage ('android\platform-tools\' + $name)
        $target = Join-Path $dest $name
        if (!(Test-Path -LiteralPath $target) -or (Get-FileHash -LiteralPath $source).Hash -ne (Get-FileHash -LiteralPath $target).Hash) {
            Copy-Item -LiteralPath $source -Destination $target -Force
        }
    }
    foreach ($name in 'gnirehtet.exe','gnirehtet.apk') {
        Copy-Item -LiteralPath (Join-Path $stage ('relay\gnirehtet-rust-win64\' + $name)) -Destination $dest -Force
    }
    $app = Join-Path $dest 'usb-ethernet.exe'
    Copy-Item -LiteralPath $env:USB_ETHERNET_SETUP -Destination $app -Force
    $shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
    $shortcut.TargetPath = $app
    $shortcut.WorkingDirectory = $dest
    $shortcut.IconLocation = $env:SystemRoot + '\System32\shell32.dll,17'
    $shortcut.Save()
    Show-SetupMessage 'Installed. Connect one Android device and open USB Ethernet on your desktop.' OK Information | Out-Null
} catch {
    Show-SetupMessage $_.Exception.Message OK Error | Out-Null
    exit 1
} finally {
    if (Test-Path -LiteralPath $stage) {Remove-Item -LiteralPath $stage -Recurse -Force}
}
