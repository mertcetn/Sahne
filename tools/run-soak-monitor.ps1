param(
    [int]$SoakSeconds = 15,
    [double]$MaxPostWarmupGrowthMiB = 32.0,
    [int]$MaxPostWarmupHandleGrowth = 64,
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $repoRoot

try {
    if (-not $SkipBuild) {
        Write-Host "Building release wallpaper-preview..."
        cargo build --release --locked -p wallpaper-preview
        if ($LASTEXITCODE -ne 0) {
            throw "Release build failed with exit code $LASTEXITCODE"
        }
    }

    $previewExe = Join-Path $repoRoot "target\release\wallpaper-preview.exe"
    if (-not (Test-Path $previewExe)) {
        throw "Release executable not found: $previewExe"
    }

    Write-Host "Running sustained resource monitor (${SoakSeconds}s animated-shapes)..."
    $proc = Start-Process -FilePath $previewExe -ArgumentList @("--example", "animated-shapes", "--seconds", "$SoakSeconds") -PassThru -WindowStyle Hidden
    $samples = @()
    $sampleIndex = 0
    while (-not $proc.HasExited) {
        try {
            $proc.Refresh()
            $samples += [PSCustomObject]@{
                Second  = $sampleIndex
                WsMiB   = [math]::Round($proc.WorkingSet64 / 1MB, 2)
                PrivMiB = [math]::Round($proc.PrivateMemorySize64 / 1MB, 2)
                Handles = $proc.HandleCount
            }
            $sampleIndex++
        } catch {
        }
        Start-Sleep -Seconds 1
    }
    $proc.WaitForExit()
    if ($proc.ExitCode -ne 0) {
        throw "Soak run failed with exit code $($proc.ExitCode)"
    }
    if ($samples.Count -lt 5) {
        throw "Insufficient resource samples collected ($($samples.Count))"
    }

    $postInit = @($samples | Where-Object { $_.PrivMiB -ge 200.0 })
    $warmup = if ($postInit.Count -ge 3) {
        $postInit[1]
    } elseif ($postInit.Count -ge 2) {
        $postInit[0]
    } else {
        $samples[[math]::Floor($samples.Count / 2)]
    }
    $final = $samples[$samples.Count - 1]
    $peakPriv = ($samples | Measure-Object -Property PrivMiB -Maximum).Maximum
    $peakWs = ($samples | Measure-Object -Property WsMiB -Maximum).Maximum
    $privGrowth = [math]::Round($final.PrivMiB - $warmup.PrivMiB, 2)
    $handleGrowth = $final.Handles - $warmup.Handles

    Write-Host "Soak summary: samples=$($samples.Count), warmupPrivMiB=$($warmup.PrivMiB), finalPrivMiB=$($final.PrivMiB), peakPrivMiB=$peakPriv, peakWsMiB=$peakWs, postWarmupPrivGrowthMiB=$privGrowth, postWarmupHandleGrowth=$handleGrowth"

    if ($privGrowth -gt $MaxPostWarmupGrowthMiB) {
        throw "Private memory grew by $privGrowth MiB after warmup (limit: $MaxPostWarmupGrowthMiB MiB)"
    }
    if ($handleGrowth -gt $MaxPostWarmupHandleGrowth) {
        throw "Handle count grew by $handleGrowth after warmup (limit: $MaxPostWarmupHandleGrowth)"
    }

    $lifecycleCases = @(
        @{ Name = "recreate-2x"; Args = @("--example", "groups-effects", "--seconds", "15", "--test-recreate", "2") },
        @{ Name = "device-loss"; Args = @("--example", "groups-effects", "--seconds", "10", "--test-device-loss") },
        @{ Name = "clock-rollover"; Args = @("--example", "clock", "--seconds", "10", "--test-clock-rollover") }
    )

    foreach ($case in $lifecycleCases) {
        Write-Host "Running lifecycle regression: $($case.Name)..."
        $p = Start-Process -FilePath $previewExe -ArgumentList $case.Args -Wait -PassThru -WindowStyle Hidden
        if ($p.ExitCode -ne 0) {
            throw "Lifecycle regression '$($case.Name)' failed with exit code $($p.ExitCode)"
        }
        Write-Host "Lifecycle regression '$($case.Name)' passed."
    }
}
finally {
    Pop-Location
}
