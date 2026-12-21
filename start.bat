@echo off
rem ReuzPlay: dev build (tauri dev). Close the installed ReuzPlay first.
cd /d "%~dp0"
if not exist node_modules call npm install || goto :fail
rem The game's plugin and the map builder the dev build installs come from target\release: built first.
call npm run build:parts || goto :fail
call npm run dev || goto :fail
exit /b 0

:fail
echo.
echo Dev build failed.
pause
exit /b 1
