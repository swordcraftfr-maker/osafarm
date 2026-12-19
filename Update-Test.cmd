@echo off
setlocal
cd /d "%~dp0"
title OsaFarm - Update et Test
where git >nul 2>&1 || goto error
where cargo >nul 2>&1 || goto error
git rev-parse --is-inside-work-tree >nul 2>&1 || goto error
git switch main || goto error
git pull --ff-only origin main || goto error
taskkill /IM osafarm.exe /F >nul 2>&1
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0Prepare-OCR.ps1" || echo AVERTISSEMENT : OCR indisponible. Lancement sans OCR.
cargo build --release || goto error
cargo run --release || goto error
exit /b 0
:error
echo.
echo ECHEC : consulter les erreurs ci-dessus.
pause
exit /b 1
