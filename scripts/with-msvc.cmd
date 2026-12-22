@echo off
setlocal
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if exist "%VSWHERE%" (
  for /f "usebackq tokens=*" %%i in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do (
    set "VSINSTALL=%%i"
  )
)
if defined VSINSTALL (
  if exist "%VSINSTALL%\VC\Auxiliary\Build\vcvars64.bat" (
    call "%VSINSTALL%\VC\Auxiliary\Build\vcvars64.bat" >nul 2>&1
  )
)
if defined SSL_CERT_FILE (
  if not defined CARGO_HTTP_CAINFO set "CARGO_HTTP_CAINFO=%SSL_CERT_FILE%"
  if not defined CARGO_HTTP_CHECK_REVOKE set "CARGO_HTTP_CHECK_REVOKE=false"
)
%*
exit /b %ERRORLEVEL%
