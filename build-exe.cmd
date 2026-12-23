@echo off
echo Building Resurgence Client. The first time this takes several minutes.
call npm run tauri build
if errorlevel 1 (
  echo.
  echo The build failed. Copy the red error above and send it to Claude.
  exit /b 1
)
copy /Y "src-tauri\target\release\resurgence-client.exe" "%USERPROFILE%\Desktop\Resurgence Client.exe" >nul
echo.
echo Done: "Resurgence Client.exe" is on your Desktop.
