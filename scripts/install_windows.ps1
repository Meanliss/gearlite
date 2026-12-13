$ErrorActionPreference = 'Stop'

# Paths are relative to the project folder, so the project can live anywhere.
# Set CARGO_TARGET_DIR if you build into a different folder.
$projectDir = Split-Path -Parent $PSScriptRoot
$targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $projectDir 'target' }
$srcExe = Join-Path $targetDir 'x86_64-pc-windows-gnullvm\release\GearLite.exe'
$srcIco = Join-Path $projectDir 'assets\gearlite.ico'

if (-not (Test-Path $srcExe)) {
    Write-Error "Release binary not found at '$srcExe'. Build it first with: cargo +stable-x86_64-pc-windows-gnu build --release"
    exit 1
}

$installDir = Join-Path $env:LOCALAPPDATA 'Programs\GearLite'
New-Item -ItemType Directory -Force -Path $installDir | Out-Null

Get-Process -Name 'GearLite' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

$dstExe = Join-Path $installDir 'GearLite.exe'
$dstIco = Join-Path $installDir 'gearlite.ico'
Copy-Item -Path $srcExe -Destination $dstExe -Force
Copy-Item -Path $srcIco -Destination $dstIco -Force

$startMenu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
$lnkPath = Join-Path $startMenu 'GearLite.lnk'
$ws = New-Object -ComObject WScript.Shell
$sc = $ws.CreateShortcut($lnkPath)
$sc.TargetPath = $dstExe
$sc.WorkingDirectory = $installDir
$sc.IconLocation = "$dstIco,0"
$sc.Description = 'GearLite - Ultra-Lightweight VGN Mouse & QMK/HE Keyboard Manager'
$sc.Save()

$appPathKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\GearLite.exe'
New-Item -Path $appPathKey -Force | Out-Null
Set-ItemProperty -Path $appPathKey -Name '(Default)' -Value $dstExe
Set-ItemProperty -Path $appPathKey -Name 'Path' -Value $installDir

$exeSizeMB = [math]::Round((Get-Item $dstExe).Length / 1MB, 2)
Write-Output "Installed EXE: $dstExe ($exeSizeMB MB)"
Write-Output "Start Menu Shortcut: $lnkPath"

# Test 1: Measure Ultra-Low-RAM Tray Daemon (--tray)
$trayProc = Start-Process -FilePath $dstExe -ArgumentList '--tray' -PassThru
Start-Sleep -Seconds 3
$tLive = Get-Process -Id $trayProc.Id -ErrorAction SilentlyContinue
if ($tLive) {
    $tWs = [math]::Round($tLive.WorkingSet64 / 1MB, 2)
    $tPm = [math]::Round($tLive.PrivateMemorySize64 / 1MB, 2)
    Write-Output "TRAY DAEMON: RUNNING (PID=$($tLive.Id), WorkingSet=${tWs} MB, PrivateMem=${tPm} MB)"
} else {
    Write-Output "TRAY DAEMON: FAILED"
    exit 1
}

# Test 2: Measure Instant GUI Window startup
$guiProc = Start-Process -FilePath $dstExe -PassThru
Start-Sleep -Seconds 2
$gLive = Get-Process -Id $guiProc.Id -ErrorAction SilentlyContinue
if ($gLive) {
    $gWs = [math]::Round($gLive.WorkingSet64 / 1MB, 2)
    $gPm = [math]::Round($gLive.PrivateMemorySize64 / 1MB, 2)
    Write-Output "GUI WINDOW:  RUNNING (PID=$($gLive.Id), Title='$($gLive.MainWindowTitle)', WorkingSet=${gWs} MB, PrivateMem=${gPm} MB)"
} else {
    Write-Output "GUI WINDOW:  FAILED"
    exit 1
}

# Test 3: Verify Windows Search Start Menu index sees GearLite.lnk
$foundLnk = Test-Path $lnkPath
Write-Output "Windows Search Start Menu Shortcut Exists: $foundLnk"

# Clean up test instances (leave user clean to launch from Windows Search!)
Stop-Process -Id $guiProc.Id -Force -ErrorAction SilentlyContinue
Stop-Process -Id $trayProc.Id -Force -ErrorAction SilentlyContinue
