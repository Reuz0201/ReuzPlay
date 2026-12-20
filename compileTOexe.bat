@echo off
rem ReuzPlay: builds the NSIS installer (target\release\bundle\nsis\ReuzPlay_<version>_x64-setup.exe), signed for
rem updates with the key kept outside the repo (%USERPROFILE%\.reuzplay\reuzplay-updater.key).
setlocal
cd /d "%~dp0"
set "KEY=%USERPROFILE%\.reuzplay\reuzplay-updater.key"
if not exist "%KEY%" (
  echo Updater key not found: %KEY%
  pause
  exit /b 1
)
for /f "usebackq delims=" %%k in ("%KEY%") do set "TAURI_SIGNING_PRIVATE_KEY=%%k"
set "TAURI_SIGNING_PRIVATE_KEY_PASSWORD="
if not exist node_modules call npm install || goto :fail
call npm run build:parts || goto :fail
call npm run build || goto :fail
echo.
echo Done: target\release\bundle\nsis
explorer "%~dp0target\release\bundle\nsis"
pause
exit /b 0

:fail
echo.
echo Build failed.
pause
exit /b 1
