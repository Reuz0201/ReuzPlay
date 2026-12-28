@echo off
cd /d "%~dp0"
node tools\reload.mjs %*
if errorlevel 1 (
  pause
  exit /b 1
)
