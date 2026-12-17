@echo off
taskkill /im dynamic-island.exe /f >nul 2>&1
timeout /t 1 /nobreak >nul
if exist "%~dp0dynamic-island.exe" "%~dp0dynamic-island.exe" --pulihkan-taskbar
reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v DynamicIslandRingan /f >nul 2>&1
reg delete "HKCU\Software\DynamicIslandRingan" /f >nul 2>&1
echo Dynamic Island sudah dihentikan, pengaturan taskbar dikembalikan, dan tidak lagi jalan otomatis saat Windows menyala.
echo Sekarang folder ini boleh dihapus.
pause
