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
echo  M0 Mod Menu v1.0.0 - Running Unit Tests ^& Release Build
echo ============================================================================
echo.

cargo test --workspace
if errorlevel 1 (
    echo [ERROR] cargo test failed!
    exit /b 1
)

echo.
echo [M0] Building release binaries (dxgi.dll + m0-preview.exe)...
cargo build --release --workspace
if errorlevel 1 (
    echo [ERROR] cargo build --release failed!
    exit /b 1
)

echo.
echo [M0] Build SUCCEEDED:
echo   - %ROOT%target\release\dxgi.dll
echo   - %ROOT%target\release\m0-preview.exe
exit /b 0
