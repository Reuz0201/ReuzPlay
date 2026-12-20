@echo off
rem ReuzPlay: dev build (tauri dev). Close the installed ReuzPlay first.
cd /d "%~dp0"
if not exist node_modules call npm install || goto :fail
call npm run dev || goto :fail
exit /b 0

:fail
echo.
echo Dev build failed.
pause
exit /b 1
