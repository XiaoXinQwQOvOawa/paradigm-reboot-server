@echo off
setlocal

cd /d "%~dp0"

set TARGET=x86_64-unknown-linux-musl
set BIN=target\%TARGET%\release\paradigm-server
set OUT=dist

rem zig refuses to use the Windows temp folder here, so keep every cache
rem inside the repository.
if not exist ".tmp" mkdir ".tmp"
if not exist ".zig-cache" mkdir ".zig-cache"
set "TMP=%CD%\.tmp"
set "TEMP=%CD%\.tmp"
set "TMPDIR=%CD%\.tmp"
set "ZIG_GLOBAL_CACHE_DIR=%CD%\.zig-cache"
set "ZIG_LOCAL_CACHE_DIR=%CD%\.zig-cache"

echo ============================================
echo  Paradigm - Linux amd64 build
echo  target: %TARGET%
echo ============================================
echo.

where cargo >nul 2>nul || goto :no_cargo
where rustup >nul 2>nul || goto :no_rustup
where zig >nul 2>nul || goto :no_zig
where cargo-zigbuild >nul 2>nul || goto :no_zigbuild

echo [build] ensuring Rust target %TARGET% ...
rustup target add %TARGET% >nul 2>&1 || goto :failed

echo [build] compiling (this can take a few minutes on the first run) ...
cargo zigbuild --release --target %TARGET%
if errorlevel 1 goto :failed

if not exist "%BIN%" goto :no_bin

echo.
echo [build] assembling %OUT% ...
if exist "%OUT%" rmdir /s /q "%OUT%"
mkdir "%OUT%" || goto :failed

copy /y "%BIN%" "%OUT%\paradigm-server" >nul || goto :failed
xcopy data "%OUT%\data" /e /i /q /y >nul || goto :failed
if exist assets xcopy assets "%OUT%\assets" /e /i /q /y >nul
if exist schema.sql copy /y schema.sql "%OUT%\schema.sql" >nul
if exist README.md copy /y README.md "%OUT%\README.md" >nul

if exist .env (
    copy /y .env "%OUT%\.env" >nul
) else (
    copy /y config.example.env "%OUT%\.env" >nul
)

echo.
echo [build] done. %OUT% contains:
dir /b "%OUT%"
echo.
echo [build] deploy: upload the whole "%OUT%" folder, then run
echo         chmod +x paradigm-server ^&^& ./paradigm-server
echo.
exit /b 0

:no_cargo
echo [error] cargo not found. Install Rust: https://rustup.rs
exit /b 1

:no_rustup
echo [error] rustup not found. Install Rust: https://rustup.rs
exit /b 1

:no_zig
echo [error] zig not found in PATH. Install zig: https://ziglang.org/download/
exit /b 1

:no_zigbuild
echo [error] cargo-zigbuild not found. Install it with:
echo         cargo install cargo-zigbuild
exit /b 1

:no_bin
echo [error] build finished but "%BIN%" is missing.
exit /b 1

:failed
echo.
echo [error] build failed.
exit /b 1