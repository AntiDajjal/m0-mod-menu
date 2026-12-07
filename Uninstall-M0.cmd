@echo off
setlocal EnableExtensions EnableDelayedExpansion
title M0 Mod Menu v1.0.0 - Uninstaller

set "PKG_DIR=%~dp0"
if "%PKG_DIR:~-1%"=="\" set "PKG_DIR=%PKG_DIR:~0,-1%"

echo.
echo ============================================================================
echo   M0 MOD MENU v1.0.0 - Clean Uninstaller
echo ============================================================================
echo.

set "LARP_DIR=%~1"
if not defined LARP_DIR (
    if exist "%PKG_DIR%\bin\larp.exe" set "LARP_DIR=%PKG_DIR%"
    if not defined LARP_DIR if exist "%PKG_DIR%\Larp\bin\larp.exe" set "LARP_DIR=%PKG_DIR%\Larp"
)

:ask_dir
if not defined LARP_DIR (
    echo Drag and drop your Larp folder here and press Enter:
    set /p "LARP_DIR=> "
)
set "LARP_DIR=!LARP_DIR:"=!"
if "!LARP_DIR:~-1!"=="\" set "LARP_DIR=!LARP_DIR:~0,-1!"
if exist "!LARP_DIR!\Larp\bin\larp.exe" set "LARP_DIR=!LARP_DIR!\Larp"

if not exist "!LARP_DIR!\bin\larp.exe" (
    echo [ERROR] Could not find "!LARP_DIR!\bin\larp.exe".
    set "LARP_DIR="
    goto ask_dir
)

set "BIN_DIR=!LARP_DIR!\bin"
set "MODS_DIR=!LARP_DIR!\mods"

if exist "!BIN_DIR!\dxgi.dll" (
    del /F /Q "!BIN_DIR!\dxgi.dll"
    echo [M0] Removed "!BIN_DIR!\dxgi.dll"
)
if exist "!BIN_DIR!\dxgi_chain.dll" (
    move /Y "!BIN_DIR!\dxgi_chain.dll" "!BIN_DIR!\dxgi.dll" >nul
    echo [M0] Restored previous third-party dxgi.dll from dxgi_chain.dll
)
if exist "!MODS_DIR!\protagonist-swap.dll.disabled-by-m0" (
    move /Y "!MODS_DIR!\protagonist-swap.dll.disabled-by-m0" "!MODS_DIR!\protagonist-swap.dll" >nul
    echo [M0] Restored standalone protagonist-swap.dll
)

echo.
echo [M0] Uninstall complete. Your settings in "!LARP_DIR!\M0ModMenu" were kept
echo      in case you reinstall later (you may delete that folder manually).
echo.
pause
exit /b 0
