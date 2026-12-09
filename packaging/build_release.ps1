param([switch]$BundleFFmpeg)
$ErrorActionPreference = "Stop"
$Root = Split-Path $PSScriptRoot -Parent
Set-Location $Root

$cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if ($env:PATH -notlike "*$cargoBin*") { $env:PATH = "$cargoBin;$env:PATH" }

Write-Host "=== [Build 1/4] Running Full Rust Workspace Test Suite ===" -ForegroundColor Cyan
& cargo test --workspace
if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }

Write-Host "=== [Build 2/4] Compiling Optimized Release Binary ===" -ForegroundColor Cyan
& cargo build --release -p lumina-app
if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed" }

Write-Host "=== [Build 3/4] Staging Slim Distribution Folder & Running Self-Check ===" -ForegroundColor Cyan
$distDir = Join-Path $Root "dist\Lumina_Photo_Studio_Rust"
if (Test-Path $distDir) { Remove-Item $distDir -Recurse -Force }
New-Item -ItemType Directory -Path "$distDir\assets\icons" -Force | Out-Null

$stagedExe = Join-Path $distDir "Lumina_Photo_Studio.exe"
Copy-Item (Join-Path $Root "target\release\lumina-app.exe") $stagedExe -Force
foreach ($f in @("lumina_icon.ico", "lumina_icon.png")) {
    $src = Join-Path $Root "assets\$f"
    if (Test-Path $src) { Copy-Item $src "$distDir\assets\$f" -Force }
}
if (Test-Path (Join-Path $Root "assets\icons")) {
    Copy-Item (Join-Path $Root "assets\icons\*.png") "$distDir\assets\icons\" -Force
}

if ($BundleFFmpeg) {
    $pyBin = "C:\Users\Kastich\Desktop\Lumina_Photos_Project\bin"
    if (Test-Path $pyBin) {
        New-Item -ItemType Directory -Path "$distDir\bin" -Force | Out-Null
        Copy-Item "$pyBin\ffmpeg.exe" "$distDir\bin\" -Force -ErrorAction SilentlyContinue
        Copy-Item "$pyBin\ffprobe.exe" "$distDir\bin\" -Force -ErrorAction SilentlyContinue
        Write-Host "  [OK] Bundled FFmpeg into dist\bin" -ForegroundColor Green
    }
}

& $stagedExe --self-check
if ($LASTEXITCODE -ne 0) { throw "Staged EXE self-check failed" }
$checkLog = Join-Path $env:LOCALAPPDATA "Lumina Photo Studio\logs\self_check.txt"
if (Test-Path $checkLog) { Write-Host "  [OK] $(Get-Content $checkLog -Raw)" -ForegroundColor Green }

Write-Host "=== [Build 4/4] Compiling Inno Setup 6 Installer & SHA256SUMS.txt ===" -ForegroundColor Cyan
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
Write-Host "[SUCCESS] Installer ready: $($setupExe.FullName) ($mb MB)" -ForegroundColor Green
Write-Host "  SHA-256: $hash" -ForegroundColor Yellow
