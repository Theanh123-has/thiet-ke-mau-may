@echo off
if "%~1"=="" if exist "%~dp0target\release\ps300b-rebuilt.exe" (
    start "" "%~dp0target\release\ps300b-rebuilt.exe"
    exit /b 0
)
call "%~dp0build.cmd" -Run %*
if errorlevel 1 (
    echo.
    echo The app could not be opened. See the build error above.
    pause
    exit /b 1
)
exit /b 0
