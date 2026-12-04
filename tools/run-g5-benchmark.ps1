param(
    [int]$Seconds = 3,
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $repoRoot

try {
    if (-not $SkipBuild) {
        Write-Host "Building release binaries (wallpaper-cli, wallpaper-preview)..."
        cargo build --release --locked -p wallpaper-cli -p wallpaper-preview
        if ($LASTEXITCODE -ne 0) {
            throw "Release build failed with exit code $LASTEXITCODE"
        }
    }

    $cliExe = Join-Path $repoRoot "target\release\wallpaper-cli.exe"
    $previewExe = Join-Path $repoRoot "target\release\wallpaper-preview.exe"
    if (-not (Test-Path $cliExe) -or -not (Test-Path $previewExe)) {
        throw "Release executables not found under target\release"
    }

    function Measure-ProcessRun {
        param(
            [string]$Label,
            [string]$FilePath,
            [string[]]$Arguments
        )

        $sw = [System.Diagnostics.Stopwatch]::StartNew()
        $proc = Start-Process -FilePath $FilePath -ArgumentList $Arguments -PassThru -WindowStyle Hidden
        $peakWsBytes = [int64]0
        $peakPrivBytes = [int64]0

        while (-not $proc.HasExited) {
            try {
                $proc.Refresh()
                if ($proc.WorkingSet64 -gt $peakWsBytes) { $peakWsBytes = $proc.WorkingSet64 }
                if ($proc.PrivateMemorySize64 -gt $peakPrivBytes) { $peakPrivBytes = $proc.PrivateMemorySize64 }
            } catch {
            }
            Start-Sleep -Milliseconds 100
        }
        $proc.WaitForExit()
        $sw.Stop()

        $cpuMs = [math]::Round($proc.TotalProcessorTime.TotalMilliseconds, 2)
        if ($proc.ExitCode -ne 0) {
            throw "Benchmark '$Label' failed with exit code $($proc.ExitCode)"
        }

        [PSCustomObject]@{
            Scenario    = $Label
            WallMs      = [math]::Round($sw.Elapsed.TotalMilliseconds, 1)
            CpuMs       = $cpuMs
            PeakWsMiB   = [math]::Round($peakWsBytes / 1MB, 2)
            PeakPrivMiB = [math]::Round($peakPrivBytes / 1MB, 2)
        }
    }

    $results = @()
    $results += Measure-ProcessRun -Label "cli-compile-image" -FilePath $cliExe -Arguments @("--compile-image-check")
    $results += Measure-ProcessRun -Label "cli-compile-groups" -FilePath $cliExe -Arguments @("--compile-groups-check")
    $results += Measure-ProcessRun -Label "preview-static-image" -FilePath $previewExe -Arguments @("--example", "image", "--seconds", "$Seconds")
    $results += Measure-ProcessRun -Label "preview-digital-clock" -FilePath $previewExe -Arguments @("--example", "clock", "--seconds", "$Seconds")
    $results += Measure-ProcessRun -Label "preview-transform-opacity" -FilePath $previewExe -Arguments @("--example", "animated-shapes", "--seconds", "$Seconds")
    $results += Measure-ProcessRun -Label "preview-groups-effects" -FilePath $previewExe -Arguments @("--example", "groups-effects", "--seconds", "$Seconds")

    Write-Host ""
    Write-Host "G5 Release Benchmark Results (Seconds=$Seconds):"
    $results | Format-Table -AutoSize
}
finally {
    Pop-Location
}
