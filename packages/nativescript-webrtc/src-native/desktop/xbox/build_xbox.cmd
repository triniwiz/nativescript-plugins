@echo off
rem Thin wrapper so the build can be started from cmd.exe; all logic is in build_xbox.ps1.
rem Usage: build_xbox.cmd [-WorkDir C:\wx] [-OutDir ...] [-Resync] [-Clean] [-Jobs N]
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0build_xbox.ps1" %*
exit /b %ERRORLEVEL%
