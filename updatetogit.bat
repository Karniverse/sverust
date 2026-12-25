@echo off
setlocal

git status
echo.

set "VERFILE=%TEMP%\sverust_ver_%RANDOM%.txt"

powershell -NoProfile -Command "$t = [IO.File]::ReadAllText((Resolve-Path 'Cargo.toml').Path); if ($t -match '(?ms)^\[workspace\.package\].*?^version\s*=\s*\x22([^\x22]+)\x22') { [IO.File]::WriteAllText($env:VERFILE, $matches[1]) }"
set "CURVER="
if exist "%VERFILE%" set /p CURVER=<"%VERFILE%"
if exist "%VERFILE%" del "%VERFILE%" >nul 2>&1

if "%CURVER%"=="" (
    echo [ERROR] Could not detect [workspace.package] version in Cargo.toml.
    pause
    exit /b 1
)

echo Current version: %CURVER%
set "NEWVER="
set /p NEWVER="New version (Enter = patch bump, minor / major / X.Y.Z, or 'keep' to stay on %CURVER%): "
if "%NEWVER%"=="" set "NEWVER=patch"

set "BUMPED=0"
if /i "%NEWVER%"=="keep" goto :after_bump
if /i "%NEWVER%"=="same" goto :after_bump
if /i "%NEWVER%"=="skip" goto :after_bump

set "SVERUST_NEWVER=%NEWVER%"
set "SVERUST_CURVER=%CURVER%"
powershell -NoProfile -Command ^
    "$cur = $env:SVERUST_CURVER;" ^
    "$in = $env:SVERUST_NEWVER.Trim();" ^
    "if ($in -eq 'patch' -or $in -eq 'minor' -or $in -eq 'major') {" ^
    "  if ($cur -notmatch '^(\d+)\.(\d+)\.(\d+)$') { [IO.File]::WriteAllText($env:VERFILE, 'ERR:Current version is not X.Y.Z'); exit 0 };" ^
    "  $maj = [int]$matches[1]; $min = [int]$matches[2]; $pat = [int]$matches[3];" ^
    "  if ($in -eq 'patch') { $pat++ } elseif ($in -eq 'minor') { $min++; $pat = 0 } else { $maj++; $min = 0; $pat = 0 };" ^
    "  $target = $maj.ToString() + '.' + $min.ToString() + '.' + $pat.ToString()" ^
    "} elseif ($in -match '^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$') {" ^
    "  $target = $in" ^
    "} else {" ^
    "  [IO.File]::WriteAllText($env:VERFILE, 'ERR:Invalid version - use patch, minor, major, or X.Y.Z'); exit 0" ^
    "};" ^
    "if ($target -eq $cur) { [IO.File]::WriteAllText($env:VERFILE, 'ERR:Version is already ' + $cur); exit 0 };" ^
    "$p = (Resolve-Path 'Cargo.toml').Path;" ^
    "$raw = [IO.File]::ReadAllText($p);" ^
    "$re = '(?ms)(^\[workspace\.package\].*?^version\s*=\s*\x22)' + [regex]::Escape($cur) + '(\x22)';" ^
    "$upd = [regex]::Replace($raw, $re, ('${1}' + $target + '${2}'), 1);" ^
    "if ($upd -eq $raw) { [IO.File]::WriteAllText($env:VERFILE, 'ERR:Failed to update Cargo.toml'); exit 0 };" ^
    "[IO.File]::WriteAllText($p, $upd, (New-Object Text.UTF8Encoding($false)));" ^
    "[IO.File]::WriteAllText($env:VERFILE, $target)"

set "BUMP_OUT="
if exist "%VERFILE%" set /p BUMP_OUT=<"%VERFILE%"
if exist "%VERFILE%" del "%VERFILE%" >nul 2>&1

if "%BUMP_OUT%"=="" (
    echo [ERROR] Version bump failed.
    pause
    exit /b 1
)
if "%BUMP_OUT:~0,4%"=="ERR:" (
    echo [ERROR] %BUMP_OUT:~4%
    pause
    exit /b 1
)

set "CURVER=%BUMP_OUT%"
set "BUMPED=1"
echo [OK] Bumped [workspace.package] version to %CURVER%.
echo Refreshing Cargo.lock...
cargo update --workspace
if errorlevel 1 (
    echo [ERROR] cargo update --workspace failed.
    pause
    exit /b 1
)

:after_bump
echo.
if "%BUMPED%"=="1" (
    set "DEFAULT_MSG=Release v%CURVER%"
) else (
    set "DEFAULT_MSG=Update"
)
set "MSG="
set /p MSG="Commit message (Enter for '%DEFAULT_MSG%'): "
if "%MSG%"=="" set "MSG=%DEFAULT_MSG%"

git add .
git commit -m "%MSG%"
if errorlevel 1 (
    echo [WARN] Nothing committed or commit failed.
    goto :maybe_publish
)

git push origin main
if errorlevel 1 (
    echo [ERROR] git push failed.
    pause
    exit /b 1
)

:maybe_publish
echo.
set "PUB="
set /p PUB="Publish v%CURVER% to crates.io? (Y/n): "
if "%PUB%"=="" set "PUB=y"
if /i not "%PUB%"=="y" goto :done

echo Running workspace tests before publishing...
cargo test --workspace
if errorlevel 1 (
    echo [ERROR] Tests failed. Aborting publish.
    pause
    exit /b 1
)

echo Publishing sverust v%CURVER%...
cargo publish -p sverust
if errorlevel 1 (
    echo [ERROR] Publishing sverust failed.
    pause
    exit /b 1
)

echo Publishing cargo-sverust v%CURVER%...
cargo publish -p cargo-sverust
if errorlevel 1 (
    echo [ERROR] Publishing cargo-sverust failed.
    pause
    exit /b 1
)

echo [OK] Both crates published as v%CURVER%!

git rev-parse -q --verify "refs/tags/v%CURVER%" >nul 2>&1
if not errorlevel 1 (
    echo [WARN] Tag v%CURVER% already exists locally; skipping tag creation.
    goto :done
)

echo Creating and pushing tag v%CURVER% for GitHub Release...
git tag "v%CURVER%"
if errorlevel 1 (
    echo [ERROR] git tag v%CURVER% failed.
    pause
    exit /b 1
)

git push origin "v%CURVER%"
if errorlevel 1 (
    echo [ERROR] git push origin v%CURVER% failed.
    pause
    exit /b 1
)

echo [OK] Tag v%CURVER% pushed — GitHub Actions will build and attach release binaries!

:done
pause
