@echo off
setlocal
cd /d "%~dp0"
set "REUZPLAY_HOT=1"
if not exist node_modules call npm install || goto :fail
cargo build --locked --release -p westplay-probe -p westplay-maps || goto :fail
cargo build --locked --profile hot -p westplay-plugin --features hot-reload --lib || goto :fail
node tools\reload.mjs || goto :fail
call npm run dev -- --no-watch || goto :fail
exit /b 0
:fail
echo Hot development startup failed.
pause
exit /b 1
