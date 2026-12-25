@echo off
setlocal
set "ROOT=%~dp0"
set "VCVARS="

if exist "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" (
    set "VCVARS=C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
) else if exist "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat" (
    set "VCVARS=C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat"
) else if exist "C:\Program Files\Microsoft Visual Studio\2022\Professional\VC\Auxiliary\Build\vcvars64.bat" (
    set "VCVARS=C:\Program Files\Microsoft Visual Studio\2022\Professional\VC\Auxiliary\Build\vcvars64.bat"
)

if defined VCVARS (
    call "%VCVARS%" >nul 2>&1
)

cd /d "%ROOT%"

echo ============================================================================
echo  M0 Universal Launcher v3.1.0 - Building Core DLL ^& Universal Desktop EXE
echo ============================================================================
echo.

cargo test --workspace
if errorlevel 1 exit /b 1

echo.
echo [M0] Building release dxgi.dll...
cargo build --release -p m0-dxgi-proxy
if errorlevel 1 exit /b 1

echo.
echo [M0] Testing and building Larp Setup, VODKA Booster, and Trainer-Only EXEs...
cargo test -p m0-setup
if errorlevel 1 exit /b 1
cargo build --release -p m0-setup
if errorlevel 1 exit /b 1

echo.
echo [M0] Build SUCCEEDED:
echo   - %ROOT%target\release\dxgi.dll
echo   - %ROOT%target\release\M0-Universal-Launcher.exe
echo   - %ROOT%target\release\M0-Mod-Menu-Larp.exe
echo   - %ROOT%target\release\M0-LarpMoreBetter-Launcher.exe
echo   - %ROOT%target\release\M0-Vodka-Booster.exe
echo   - %ROOT%target\release\VIctory-Bogdy-nvidia-Launcher.exe
echo   - %ROOT%target\release\M0-Trainer-Only.exe
exit /b 0
