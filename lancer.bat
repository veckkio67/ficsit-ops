@echo off
rem ---------------------------------------------------------------------
rem  FICSIT OPS - lanceur
rem  Double-clic : ouvre l'application. Si l'executable n'existe pas
rem  encore, le compile une fois (plusieurs minutes), puis le lance.
rem ---------------------------------------------------------------------
setlocal
cd /d "%~dp0"

if exist "target\release\ficsit-ops.exe" (
    start "" "target\release\ficsit-ops.exe"
    exit /b
)

echo Compilation de FICSIT OPS (premiere fois : plusieurs minutes)...
cargo build --release
if errorlevel 1 (
    echo.
    echo Echec de la compilation. Verifie que Rust et les Build Tools MSVC
    echo sont installes, puis relance ce fichier.
    pause
    exit /b 1
)

start "" "target\release\ficsit-ops.exe"
exit /b
