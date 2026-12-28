@echo off
rem Builds the Likizo Windows installer (.exe). Run it on a Windows 10 or 11 PC, from the project folder or from scripts\.
setlocal
cd /d "%~dp0"
if not exist package.json cd ..
if not exist package.json ( echo Run this from the Likizo project folder. & goto :fail )

set MISSING=
where node  >nul 2>nul || ( echo MISSING: Node.js LTS            https://nodejs.org & set MISSING=1 )
where cargo >nul 2>nul || ( echo MISSING: Rust ^(rustup, MSVC^)     https://rustup.rs & set MISSING=1 )
where perl  >nul 2>nul || ( echo MISSING: Strawberry Perl        https://strawberryperl.com & set MISSING=1 )
if defined MISSING (
  echo.
  echo Also install "Visual Studio Build Tools" with "Desktop development with C++".
  echo Then open a NEW window and run this file again.
  goto :fail
)

echo Installing the pnpm package manager...
call npm install -g pnpm@9.15.0 || goto :fail
echo Downloading what the app needs...
call pnpm install --frozen-lockfile || goto :fail
echo Building. The first time takes 10 to 30 minutes...
call pnpm tauri build --bundles nsis || goto :fail

echo.
echo DONE. The installer is in src-tauri\target\release\bundle\nsis\
explorer "src-tauri\target\release\bundle\nsis"
pause
exit /b 0

:fail
echo.
echo The build did not finish. Read the messages above.
pause
exit /b 1
