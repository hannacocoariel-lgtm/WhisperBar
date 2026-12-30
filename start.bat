@echo off
setlocal
set "ROOT=%~dp0"
if not exist "%ROOT%app\whisperbar.exe" (
  echo WhisperBar wurde noch nicht gebaut. Starte scripts\build.ps1 in MSYS2 UCRT64.
  exit /b 1
)
start "WhisperBar" "%ROOT%app\whisperbar.exe"
endlocal
