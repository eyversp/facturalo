@echo off
setlocal
cd /d "%~dp0"
if exist "target\release\facturalo.exe" (start "" "target\release\facturalo.exe" %* & goto :eof)
where cargo >nul 2>nul || (
  echo Rust is not installed. Get it from https://rustup.rs or download the ready-made build:
  echo https://github.com/eyversp/facturalo/releases/latest
  pause & goto :eof
)
echo First run: building facturalo in release mode. This takes a few minutes...
cargo build --release || (pause & goto :eof)
start "" "target\release\facturalo.exe" %*
