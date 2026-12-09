$ErrorActionPreference = "Stop"
$RustExe = "C:\Users\Kastich\Desktop\Lumina_Photo_Studio_Rust\target\release\lumina-app.exe"
$PyDist  = "C:\Users\Kastich\Desktop\Lumina_Photos_Project\dist\Lumina_Photo_Studio"
$PyExe   = Join-Path $PyDist "Lumina_Photo_Studio.exe"

function Measure-AvgMs([string]$Exe, [string[]]$ArgList, [int]$Runs = 3) {
    $times = @()
    for ($i = 0; $i -lt $Runs; $i++) {
        $sw = [System.Diagnostics.Stopwatch]::StartNew()
        & $Exe @ArgList | Out-Null
        $sw.Stop()
        $times += $sw.Elapsed.TotalMilliseconds
    }
    return [math]::Round(($times | Measure-Object -Average).Average, 1)
}

function Measure-IdleRamMb([string]$Exe, [string]$WorkDir) {
    $proc = Start-Process -FilePath $Exe -WorkingDirectory $WorkDir -PassThru
    Start-Sleep -Seconds 3
    $proc.Refresh()
    $ramMb = [math]::Round($proc.WorkingSet64 / 1MB, 1)
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    return $ramMb
}

$rustSizeMb = [math]::Round((Get-Item $RustExe).Length / 1MB, 2)
$pySizeMb   = if (Test-Path $PyDist) { [math]::Round(((Get-ChildItem $PyDist -Recurse -File | Measure-Object -Property Length -Sum).Sum) / 1MB, 2) } else { 0 }

$rustCheckMs = Measure-AvgMs $RustExe @("--self-check") 3
$pyCheckMs   = if (Test-Path $PyExe) { Measure-AvgMs $PyExe @("--self-check") 3 } else { 0 }

$rustRamMb = Measure-IdleRamMb $RustExe (Split-Path $RustExe -Parent)
$pyRamMb   = if (Test-Path $PyExe) { Measure-IdleRamMb $PyExe $PyDist } else { 0 }

Write-Host "`n================ LUMINA PHOTO STUDIO: RUST vs PYTHON ================" -ForegroundColor Cyan
Write-Host ("{0,-28} | {1,14} | {2,14}" -f "Metric", "Python v1.5.1", "Rust Native") -ForegroundColor Yellow
Write-Host ("-" * 64)
Write-Host ("{0,-28} | {1,11} MB | {2,11} MB" -f "App Footprint (Disk)", $pySizeMb, $rustSizeMb)
Write-Host ("{0,-28} | {1,11} ms | {2,11} ms" -f "Cold --self-check Startup", $pyCheckMs, $rustCheckMs)
Write-Host ("{0,-28} | {1,11} MB | {2,11} MB" -f "Live Idle RAM (305 items)", $pyRamMb, $rustRamMb)
Write-Host "====================================================================`n" -ForegroundColor Cyan