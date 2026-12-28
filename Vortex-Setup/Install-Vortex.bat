@echo off
title Vortex Installer
:: Auto-request Administrator privileges (UAC)
net session >nul 2>&1
if %errorLevel% neq 0 (
    powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b
)

echo ========================================
echo         Installing Vortex v0.2
echo ========================================
echo.

powershell -NoProfile -ExecutionPolicy Bypass -Command ^
  "$src = Join-Path '%~dp0' 'vortex.exe';" ^
  "if (-not (Test-Path $src)) { Write-Host 'ERROR: vortex.exe tidak ditemukan di folder yang sama!' -ForegroundColor Red; exit 1 }" ^
  "$dstDir = 'C:\Program Files\Vortex';" ^
  "$dstExe = Join-Path $dstDir 'vortex.exe';" ^
  "Stop-Process -Name 'vortex' -Force -ErrorAction SilentlyContinue;" ^
  "Start-Sleep -Milliseconds 300;" ^
  "New-Item -ItemType Directory -Force -Path $dstDir | Out-Null;" ^
  "Copy-Item -Path $src -Destination $dstExe -Force;" ^
  "try { Add-MpPreference -ControlledFolderAccessAllowedApplications $dstExe -ErrorAction Stop; Write-Host '[OK] Ditambahkan ke Windows Defender Allowlist' -ForegroundColor Green } catch { Write-Host '[INFO] Controlled Folder Access dilewati (tidak aktif / non-Defender)' -ForegroundColor Yellow };" ^
  "$ffExe = Join-Path $dstDir 'ffmpeg.exe';" ^
  "$localFf = Join-Path '%~dp0' 'ffmpeg.exe';" ^
  "$ff = Get-Command ffmpeg -ErrorAction SilentlyContinue;" ^
  "if ((Test-Path $localFf) -and -not (Test-Path $ffExe)) {" ^
  "  Copy-Item -Path $localFf -Destination $ffExe -Force;" ^
  "  Write-Host '[OK] FFmpeg disalin dari paket installer (offline)' -ForegroundColor Green;" ^
  "} elseif (-not (Test-Path $ffExe) -and -not $ff -and -not (Test-Path 'C:\ffmpeg\bin\ffmpeg.exe')) {" ^
  "  Write-Host '[...] Mengunduh FFmpeg (~90 MB, sekali saja)...' -ForegroundColor Cyan;" ^
  "  try {" ^
  "    $zip = Join-Path $env:TEMP 'vortex_ffmpeg.zip';" ^
  "    $extDir = Join-Path $env:TEMP 'vortex_ffmpeg_ext';" ^
  "    Remove-Item -Path $zip, $extDir -Recurse -Force -ErrorAction SilentlyContinue;" ^
  "    curl.exe -L --progress-bar -o $zip 'https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip';" ^
  "    if (-not (Test-Path $zip)) { throw 'Download gagal' };" ^
  "    Write-Host '[...] Mengekstrak FFmpeg...' -ForegroundColor Cyan;" ^
  "    New-Item -ItemType Directory -Force -Path $extDir | Out-Null;" ^
  "    tar.exe -xf $zip -C $extDir;" ^
  "    $found = Get-ChildItem -Path $extDir -Filter 'ffmpeg.exe' -Recurse | Select-Object -First 1;" ^
  "    if ($found) {" ^
  "      Copy-Item -Path $found.FullName -Destination $ffExe -Force;" ^
  "      Write-Host '[OK] FFmpeg terpasang di C:\Program Files\Vortex\ffmpeg.exe' -ForegroundColor Green;" ^
  "    }" ^
  "    Remove-Item -Path $zip, $extDir -Recurse -Force -ErrorAction SilentlyContinue;" ^
  "  } catch {" ^
  "    Write-Host '[WARN] Gagal mengunduh FFmpeg otomatis (cek koneksi internet).' -ForegroundColor Yellow;" ^
  "  }" ^
  "} else { Write-Host '[OK] FFmpeg sudah tersedia' -ForegroundColor Green };" ^
  "if (Test-Path $ffExe) { try { Add-MpPreference -ControlledFolderAccessAllowedApplications $ffExe -ErrorAction SilentlyContinue } catch {} };" ^
  "$ws = New-Object -ComObject WScript.Shell;" ^
  "$lnk = $ws.CreateShortcut([Environment]::GetFolderPath('CommonStartMenu') + '\Programs\Vortex.lnk');" ^
  "$lnk.TargetPath = $dstExe;" ^
  "$lnk.WorkingDirectory = $dstDir;" ^
  "$icoSrc = Join-Path '%~dp0' 'vortex.ico';" ^
  "if (Test-Path $icoSrc) { Copy-Item -Path $icoSrc -Destination (Join-Path $dstDir 'vortex.ico') -Force; $lnk.IconLocation = (Join-Path $dstDir 'vortex.ico') };" ^
  "$lnk.Description = 'Vortex - Lightweight Local File Converter';" ^
  "$lnk.Save();" ^
  "Write-Host '[OK] Shortcut Start Menu dibuat' -ForegroundColor Green;" ^
  "Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'Vortex' -Value ('\"' + $dstExe + '\"');" ^
  "Write-Host '[OK] Auto-start Windows diaktifkan' -ForegroundColor Green;" ^
  "Start-Process -FilePath 'explorer.exe' -ArgumentList $dstExe;" ^
  "Write-Host '[OK] Vortex sudah berjalan di System Tray!' -ForegroundColor Cyan"

echo.
echo Instalasi selesai! Kamu bisa langsung drag file di Explorer/Desktop/RustyFiles.
pause
