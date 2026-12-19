@echo off
setlocal
cd /d "%~dp0"
where cargo >nul 2>&1
if errorlevel 1 (
 echo Rust est absent. Installez Rust depuis https://rustup.rs/ puis relancez.
 pause
 exit /b 1
)
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0Prepare-OCR.ps1"
if errorlevel 1 (
 echo AVERTISSEMENT : OCR indisponible. Lancement sans OCR.
)
echo Compilation et lancement de OsaFarm...
cargo run --release
if errorlevel 1 (
 echo Echec. Verifiez les outils C++ Visual Studio et les erreurs ci-dessus.
 pause
 exit /b 1
)
