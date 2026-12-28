@echo off
title Vortex Uninstaller
net session >nul 2>&1
if %errorLevel% neq 0 (
    powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b
)

echo ========================================
echo        Uninstalling Vortex
echo ========================================
echo.

powershell -NoProfile -ExecutionPolicy Bypass -Command ^
  "$dstDir = 'C:\Program Files\Vortex';" ^
  "$dstExe = Join-Path $dstDir 'vortex.exe';" ^
  "Stop-Process -Name 'vortex' -Force -ErrorAction SilentlyContinue;" ^
  "Start-Sleep -Milliseconds 300;" ^
  "Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'Vortex' -ErrorAction SilentlyContinue;" ^
  "Remove-Item -Path ([Environment]::GetFolderPath('CommonStartMenu') + '\Programs\Vortex.lnk') -Force -ErrorAction SilentlyContinue;" ^
  "try { Remove-MpPreference -ControlledFolderAccessAllowedApplications $dstExe -ErrorAction SilentlyContinue } catch {};" ^
  "$ffExe = Join-Path $dstDir 'ffmpeg.exe';" ^
  "try { Remove-MpPreference -ControlledFolderAccessAllowedApplications $ffExe -ErrorAction SilentlyContinue } catch {};" ^
  "if (Test-Path $dstDir) { Remove-Item -Path $dstDir -Recurse -Force };" ^
  "Write-Host '[OK] Vortex berhasil di-uninstall bersih.' -ForegroundColor Green"

echo.
pause
