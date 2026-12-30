# Automated regression check for `cargo sverust pack` (HTTP, Desktop, Android).
# Run from repo root:  powershell -ExecutionPolicy Bypass -File scripts/smoke-pack.ps1

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
$cliManifest = Join-Path $repoRoot "cli\Cargo.toml"
$work = Join-Path $env:TEMP "sverust-smoke-pack"

if (Test-Path $work) { Remove-Item $work -Recurse -Force }
New-Item -ItemType Directory -Force -Path "$work\site\assets\sub", "$work\out" | Out-Null

$singleHtml = "$work\single.html"
Set-Content -Path $singleHtml -Value '<!doctype html><html><head><title>Smoke</title></head><body><h1>SVERUST_SMOKE_OK</h1></body></html>' -Encoding UTF8
Set-Content -Path "$work\site\index.html" -Value '<!doctype html><html><body><script src="/assets/sub/app.js"></script></body></html>' -Encoding UTF8
Set-Content -Path "$work\site\assets\sub\app.js" -Value 'console.log("ok");' -Encoding UTF8
Set-Content -Path "$work\hide.css" -Value '.ad { display: none !important; }' -Encoding UTF8
Set-Content -Path "$work\patch.js" -Value 'console.log("inject-ok");' -Encoding UTF8

try {
    Write-Host "=== 1. pack single HTML -> HTTP server ==="
    cargo run --quiet --manifest-path $cliManifest -- pack $singleHtml --server --name smoke-http --out "$work\out"
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "=== 2. pack single HTML -> Desktop (icon, tray, single-instance, inject) ==="
    cargo run --quiet --manifest-path $cliManifest -- pack $singleHtml --desktop --name smoke-desk --title "Smoke" --bg-color "#0e1015" --single-instance --inject-css "$work\hide.css" --inject-js "$work\patch.js" --out "$work\out"
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "=== 3. pack nested folder -> Android APK (POSIX paths + adaptive icon + signature) ==="
    $sdk = @($env:ANDROID_HOME, $env:ANDROID_SDK_ROOT, "$env:LOCALAPPDATA\Android\Sdk") | Where-Object { $_ -and (Test-Path "$_\build-tools") } | Select-Object -First 1
    $jar = Get-Command jar -ErrorAction SilentlyContinue
    if (-not $jar -and $env:JAVA_HOME -and (Test-Path "$env:JAVA_HOME\bin\jar.exe")) {
        $jar = "$env:JAVA_HOME\bin\jar.exe"
    }
    if ($sdk -and $jar) {
        $jarExe = if ($jar -is [string]) { $jar } else { $jar.Source }
        cargo run --quiet --manifest-path $cliManifest -- pack "$work\site" --android --name smoke-apk --title "Smoke" --bg-color "#0e1015" --inject-css "$work\hide.css" --inject-js "$work\patch.js" --out "$work\out"
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

        $apk = "$work\out\smoke-apk.apk"
        $entries = & $jarExe tf $apk
        $bad = $entries | Where-Object { $_ -like "*\*" }
        if ($bad) { throw "Backslash ZIP entry found in APK: $bad" }
        if (-not ($entries -contains "assets/www/index.html")) { throw "Missing assets/www/index.html in APK" }
        if (-not ($entries -contains "assets/www/assets/sub/app.js")) { throw "Missing assets/www/assets/sub/app.js in APK" }
        if (-not ($entries -contains "assets/sverust-inject.js")) { throw "Missing assets/sverust-inject.js in APK" }
        if (-not ($entries -contains "res/mipmap-anydpi-v26/ic_launcher.xml")) { throw "Missing adaptive icon XML in APK" }

        $apksigner = Get-ChildItem "$sdk\build-tools\*\apksigner.bat" | Sort-Object FullName -Descending | Select-Object -First 1
        if ($apksigner) {
            & $apksigner.FullName verify $apk
            if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        } else {
            Write-Host "[warn] apksigner.bat not found; skipped signature check"
        }
        Write-Host "[OK] Android APK checks passed"
    } else {
        Write-Host "[skip] Android SDK or JDK jar not found; skipped APK smoke check"
    }

    Write-Host "=== Summary ==="
    Get-Item "$work\out\*" | Select-Object Name, Length, @{Name='KB';Expression={[math]::Round($_.Length/1024,1)}} | Format-Table -AutoSize
    Write-Host "[OK] All pack smoke checks passed."
} finally {
    if (Test-Path $work) { Remove-Item $work -Recurse -Force }
}
