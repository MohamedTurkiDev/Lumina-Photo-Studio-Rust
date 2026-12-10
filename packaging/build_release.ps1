param([switch]$BundleFFmpeg)
$ErrorActionPreference = "Stop"
$Root = Split-Path $PSScriptRoot -Parent
Set-Location $Root

$cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if ($env:PATH -notlike "*$cargoBin*") { $env:PATH = "$cargoBin;$env:PATH" }

Write-Host "=== [Build 1/5] Running Full Rust Workspace Test Suite ===" -ForegroundColor Cyan
& cargo test --workspace
if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }

Write-Host "=== [Build 2/5] Compiling Universal Win 8.1/10/11 Binary (x86_64-win7-windows-msvc + Static CRT) ===" -ForegroundColor Cyan
& cargo +nightly build --release -p lumina-app -Z build-std --target x86_64-win7-windows-msvc
if ($LASTEXITCODE -ne 0) { throw "cargo +nightly win7 build failed" }

Write-Host "=== [Build 3/5] Staging Standalone Distribution Folder (EXE + Icons + UltraFace + FFmpeg) ===" -ForegroundColor Cyan
$distDir = Join-Path $Root "dist\Lumina_Photo_Studio_Rust"
if (Test-Path $distDir) { Remove-Item $distDir -Recurse -Force }
New-Item -ItemType Directory -Path "$distDir\assets\icons" -Force | Out-Null
New-Item -ItemType Directory -Path "$distDir\assets\models" -Force | Out-Null

$stagedExe = Join-Path $distDir "Lumina_Photo_Studio.exe"
Copy-Item (Join-Path $Root "target\x86_64-win7-windows-msvc\release\lumina-app.exe") $stagedExe -Force
foreach ($f in @("lumina_icon.ico", "lumina_icon.png")) {
    $src = Join-Path $Root "assets\$f"
    if (Test-Path $src) { Copy-Item $src "$distDir\assets\$f" -Force }
}
if (Test-Path (Join-Path $Root "assets\icons")) {
    Copy-Item (Join-Path $Root "assets\icons\*.png") "$distDir\assets\icons\" -Force
}
$faceModel = Join-Path $Root "assets\models\version-RFB-320.onnx"
if (Test-Path $faceModel) {
    Copy-Item $faceModel "$distDir\assets\models\" -Force
    Write-Host "  [OK] Staged pure-Rust UltraFace model (version-RFB-320.onnx)" -ForegroundColor Green
}

if ($BundleFFmpeg) {
    $ffSrc = @((Join-Path $Root "bin"), "C:\Users\Kastich\Desktop\Lumina_Photos_Project\bin") | Where-Object { Test-Path (Join-Path $_ "ffmpeg.exe") } | Select-Object -First 1
    if (-not $ffSrc) { throw "Windows 8.1 ffmpeg.exe not found in bin\" }
    New-Item -ItemType Directory -Path "$distDir\bin" -Force | Out-Null
    Copy-Item "$ffSrc\ffmpeg.exe" "$distDir\bin\" -Force
    if (Test-Path "$ffSrc\ffprobe.exe") { Copy-Item "$ffSrc\ffprobe.exe" "$distDir\bin\" -Force }
    Get-ChildItem $ffSrc -Filter "*.dll" -ErrorAction SilentlyContinue | ForEach-Object { Copy-Item $_.FullName "$distDir\bin\" -Force }
    $ffVer = & "$distDir\bin\ffmpeg.exe" -version 2>&1
    if ($LASTEXITCODE -ne 0) { throw "Staged ffmpeg.exe failed verification" }
    Write-Host "  [OK] Bundled & verified FFmpeg: $($ffVer[0])" -ForegroundColor Green
}

& $stagedExe --self-check
if ($LASTEXITCODE -ne 0) { throw "Staged EXE self-check failed" }
$checkLog = Join-Path $env:LOCALAPPDATA "Lumina Photo Studio\logs\self_check.txt"
if (Test-Path $checkLog) { Write-Host "  [OK] $(Get-Content $checkLog -Raw)" -ForegroundColor Green }

Write-Host "=== [Build 4/5] Verifying PE Subsystem & Imported DLLs for Windows 8.1 ===" -ForegroundColor Cyan
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$dumpbin = $null
if (Test-Path $vswhere) {
    $vsPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if ($vsPath) {
        $dumpbin = Get-ChildItem (Join-Path $vsPath "VC\Tools\MSVC") -Recurse -Filter "dumpbin.exe" -ErrorAction SilentlyContinue | Where-Object { $_.FullName -like "*Hostx64\x64*" } | Select-Object -First 1 -ExpandProperty FullName
    }
}
if ($dumpbin) {
    & $dumpbin /headers $stagedExe | Select-String -Pattern "operating system version|subsystem version"
    Write-Host "  Imported DLLs:" -ForegroundColor Yellow
    & $dumpbin /dependents $stagedExe | Select-String -Pattern "\.dll$"
}

Write-Host "=== [Build 5/5] Compiling Standalone Inno Setup 6 Installer & SHA256SUMS.txt ===" -ForegroundColor Cyan
$iscc = @(
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
) | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw "Inno Setup 6 (ISCC.exe) not found" }

& $iscc (Join-Path $PSScriptRoot "Lumina_Setup.iss")
if ($LASTEXITCODE -ne 0) { throw "ISCC failed" }

$instDir = Join-Path $Root "dist_installer"
$setupExe = Get-ChildItem $instDir -Filter "Lumina_Photo_Studio_Rust_Setup_*.exe" | Sort-Object LastWriteTime -Descending | Select-Object -First 1
$hash = (Get-FileHash $setupExe.FullName -Algorithm SHA256).Hash
$sumFile = Join-Path $instDir "SHA256SUMS.txt"
[System.IO.File]::WriteAllText($sumFile, "$hash  $($setupExe.Name)`r`n", [System.Text.UTF8Encoding]::new($false))

$mb = [math]::Round($setupExe.Length / 1MB, 2)
Write-Host "[SUCCESS] Standalone Win 8.1/10/11 Installer ready: $($setupExe.FullName) ($mb MB)" -ForegroundColor Green
Write-Host "  SHA-256: $hash" -ForegroundColor Yellow
