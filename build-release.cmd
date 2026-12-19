@echo off
rem Builds the installer to give to other people. Run it from this folder.
rem It uses the icons already in src-tauri\icons (yours) and never replaces them.
echo Building Resurgence Client. The first time this takes several minutes...
call npm run tauri build
if errorlevel 1 goto failed

for %%f in (src-tauri\target\release\bundle\nsis\*-setup.exe) do copy /Y "%%f" "%USERPROFILE%\Desktop\" >nul
echo.
echo Done. The installer is on your Desktop.
echo Note: this version only plays with a real Microsoft account.
exit /b 0

:failed
echo.
echo The build failed. Copy the red error above and send it to Claude.
exit /b 1
