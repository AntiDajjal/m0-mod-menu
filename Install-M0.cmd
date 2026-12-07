@echo off
setlocal EnableExtensions EnableDelayedExpansion
title M0 Mod Menu v1.0.0 - Installer

set "PKG_DIR=%~dp0"
if "%PKG_DIR:~-1%"=="\" set "PKG_DIR=%PKG_DIR:~0,-1%"

rem Locate built dxgi.dll (works both inside extracted release ZIP and inside source repo)
set "SRC_DLL="
if exist "%PKG_DIR%\dxgi.dll" set "SRC_DLL=%PKG_DIR%\dxgi.dll"
if not defined SRC_DLL if exist "%PKG_DIR%\target\release\dxgi.dll" set "SRC_DLL=%PKG_DIR%\target\release\dxgi.dll"

set "SRC_TRAINER=%PKG_DIR%\assets\trainer"

echo.
echo ============================================================================
echo   M0 MOD MENU v1.0.0 - Auto-Tuning DX12 Performance Suite ^& GTA VI Trainer
echo ============================================================================
echo.

if not defined SRC_DLL (
    echo [ERROR] dxgi.dll not found beside Install-M0.cmd or in target\release\dxgi.dll.
    echo         If building from source, run Build-M0.cmd first.
    pause
    exit /b 1
)

rem 1. Resolve target Larp folder (drag-and-drop arg, local detection, or interactive prompt)
set "LARP_DIR=%~1"
if defined LARP_DIR (
    if "%LARP_DIR:~-1%"=="\" set "LARP_DIR=%LARP_DIR:~0,-1%"
    if exist "%LARP_DIR%\Larp\bin\larp.exe" set "LARP_DIR=%LARP_DIR%\Larp"
)

if not defined LARP_DIR (
    if exist "%PKG_DIR%\bin\larp.exe" set "LARP_DIR=%PKG_DIR%"
    if not defined LARP_DIR if exist "%PKG_DIR%\Larp\bin\larp.exe" set "LARP_DIR=%PKG_DIR%\Larp"
    if not defined LARP_DIR if exist "%PKG_DIR%\..\bin\larp.exe" (
        for %%I in ("%PKG_DIR%\..") do set "LARP_DIR=%%~fI"
    )
    if not defined LARP_DIR if exist "%PKG_DIR%\..\Larp\bin\larp.exe" (
        for %%I in ("%PKG_DIR%\..\Larp") do set "LARP_DIR=%%~fI"
    )
)

:ask_dir
if not defined LARP_DIR (
    echo Drag and drop your Larp folder here ^(the folder containing bin\larp.exe^)
    echo and press Enter:
    echo.
    set /p "LARP_DIR=> "
)
set "LARP_DIR=!LARP_DIR:"=!"
if "!LARP_DIR:~-1!"=="\" set "LARP_DIR=!LARP_DIR:~0,-1!"
if exist "!LARP_DIR!\Larp\bin\larp.exe" set "LARP_DIR=!LARP_DIR!\Larp"

if not exist "!LARP_DIR!\bin\larp.exe" (
    echo.
    echo [ERROR] Could not find "!LARP_DIR!\bin\larp.exe".
    echo         Please select your Larp folder ^(or the GTA VI folder containing Larp\^).
    echo.
    set "LARP_DIR="
    goto ask_dir
)

set "BIN_DIR=!LARP_DIR!\bin"
set "M0_DIR=!LARP_DIR!\M0ModMenu"
set "TRAINER_DIR=!M0_DIR!\trainer"
set "MODS_DIR=!LARP_DIR!\mods"

echo Target Larp Folder : !LARP_DIR!
echo.

rem 2. Ensure larp.exe is not currently running (file lock safety)
tasklist /FI "IMAGENAME eq larp.exe" 2>nul | find /I "larp.exe" >nul
if not errorlevel 1 (
    echo [WARN] larp.exe is currently running! Close Larp first, then press any key to continue.
    pause
)

rem 3. Safely preserve any non-M0 third-party dxgi.dll (ReShade / SpecialK / etc.) as dxgi_chain.dll
if exist "!BIN_DIR!\dxgi.dll" (
    set "CHECK_DLL=!BIN_DIR!\dxgi.dll"
    powershell -NoProfile -Command "$b=[IO.File]::ReadAllBytes($env:CHECK_DLL); $s=[Text.Encoding]::ASCII.GetString($b); if($s.Contains('M0ModMenuProxyMarker') -or $s.Contains('LarpBoostProxyMarker')){ exit 10 } else { exit 20 }"
    if !errorlevel! equ 20 (
        if not exist "!BIN_DIR!\dxgi_chain.dll" (
            echo [M0] Preserving existing third-party dxgi.dll as dxgi_chain.dll for automatic chaining...
            move /Y "!BIN_DIR!\dxgi.dll" "!BIN_DIR!\dxgi_chain.dll" >nul
        )
    )
)

rem 4. Install dxgi.dll & built-in trainer data
echo [M0] Installing dxgi.dll -> "!BIN_DIR!\dxgi.dll"
copy /Y "%SRC_DLL%" "!BIN_DIR!\dxgi.dll" >nul
if errorlevel 1 (
    echo [ERROR] Could not copy dxgi.dll. Make sure larp.exe is closed and folder is writable.
    pause
    exit /b 1
)

if not exist "!TRAINER_DIR!" mkdir "!TRAINER_DIR!"
if exist "%SRC_TRAINER%\rvas.json" (
    echo [M0] Installing trainer database ^(rvas.json + names.json^) -> "!TRAINER_DIR!"
    copy /Y "%SRC_TRAINER%\rvas.json" "!TRAINER_DIR!\rvas.json" >nul
)
if exist "%SRC_TRAINER%\names.json" (
    copy /Y "%SRC_TRAINER%\names.json" "!TRAINER_DIR!\names.json" >nul
)

rem 5. Migrate any standalone protagonist-swap.ini and disable duplicate standalone DLL (already built into M0!)
if exist "!MODS_DIR!\protagonist-swap.ini" (
    if not exist "!TRAINER_DIR!\protagonist-swap.ini" (
        echo [M0] Migrating existing protagonist-swap.ini -> "!TRAINER_DIR!\protagonist-swap.ini"
        copy /Y "!MODS_DIR!\protagonist-swap.ini" "!TRAINER_DIR!\protagonist-swap.ini" >nul
    )
)
if exist "!MODS_DIR!\protagonist-swap.dll" (
    echo [M0] Disabling standalone Larp\mods\protagonist-swap.dll ^(merged natively into M0 Mod Menu!^)
    move /Y "!MODS_DIR!\protagonist-swap.dll" "!MODS_DIR!\protagonist-swap.dll.disabled-by-m0" >nul
)

echo.
echo ============================================================================
echo   M0 MOD MENU v1.0.0 INSTALLED SUCCESSFULLY!
echo ============================================================================
echo.
echo   On first launch, M0 automatically detects your GPU, VRAM, CPU, RAM ^&
echo   monitor and tunes Larp specifically for your PC!
echo.
echo   Hotkeys in-game:
echo     [Insert]          Open / Close M0 Mod Menu (Boost + Auto-Tune)
echo     [F4]              Open Built-In GTA VI Trainer ^& Protagonist Swap
echo     [Tab]             Switch between Boost and Trainer tabs
echo     [F6]              Instant Teleport to Waypoint
echo     [Ctrl + Insert]   Toggle Telemetry HUD
echo     [Alt  + Insert]   Cycle Smart Presets
echo     [LB + D-Pad R]    Gamepad toggle
echo.
pause
exit /b 0
