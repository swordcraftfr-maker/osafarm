@echo off
setlocal
cd /d "%~dp0" || exit /b 1
where cargo >nul 2>&1 || (
    echo Rust absent. Installez Rust et les outils Visual Studio C++ x64.
    goto error
)
set "CARGO_TARGET_DIR=%CD%\target"
cargo build --locked --release --bin osafarm || goto error
set "BINARY=%CARGO_TARGET_DIR%\release\osafarm.exe"
rem Check the PE32+ subsystem before publishing the GUI executable.
powershell.exe -NoProfile -NonInteractive -Command "$ErrorActionPreference='Stop'; $r=[IO.BinaryReader]::new([IO.File]::OpenRead($env:BINARY)); try { $r.BaseStream.Position=60; $pe=$r.ReadInt32(); $r.BaseStream.Position=$pe; if ($r.ReadUInt32() -ne 0x4550 -or $r.ReadUInt16() -ne 0x8664) {throw 'Format Windows x64 attendu'}; $r.BaseStream.Position=$pe+92; if ($r.ReadUInt16() -ne 2) {throw 'Sous-systeme graphique attendu'} } finally { $r.Dispose() }" || goto error
copy /y "%BINARY%" "%CD%\OsaFarm.exe" >nul || goto error
echo Pret : "%CD%\OsaFarm.exe"
exit /b 0

:error
echo Echec de la compilation ou de la copie. Fermez OsaFarm avant de reessayer.
pause
exit /b 1
