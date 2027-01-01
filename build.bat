@echo off
rem Builds build\NierTrainer.exe using Rust (Cargo).
setlocal
cd /d "%~dp0"
cargo build --release || exit /b 1
if not exist build mkdir build
copy /y "target\release\NierTrainer.exe" "build\NierTrainer.exe" >nul || exit /b 1
echo.
echo OK: %~dp0build\NierTrainer.exe
