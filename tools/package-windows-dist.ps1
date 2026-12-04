param(
    [string]$Revision = "",
    [string]$OutputDir = "dist"
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $repoRoot

try {
    if ([string]::IsNullOrWhiteSpace($Revision)) {
        $Revision = (git rev-parse --short HEAD).Trim()
        if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($Revision)) {
            $Revision = "local"
        }
    }

    $releaseDir = Join-Path $repoRoot "target\release"
    $requiredBins = @(
        "wallpaper-cli.exe",
        "wallpaper-preview.exe",
        "wallpaper-sandbox-probe.exe",
        "wallpaper-tray.exe"
    )
    foreach ($bin in $requiredBins) {
        $binPath = Join-Path $releaseDir $bin
        if (-not (Test-Path $binPath)) {
            throw "Required release binary missing: $binPath"
        }
    }

    $distPath = Join-Path $repoRoot $OutputDir
    if (Test-Path $distPath) {
        Remove-Item -Path $distPath -Recurse -Force
    }
    New-Item -ItemType Directory -Path $distPath | Out-Null

    $stagingDir = Join-Path $distPath "staging"
    New-Item -ItemType Directory -Path $stagingDir | Out-Null

    foreach ($bin in $requiredBins) {
        Copy-Item -Path (Join-Path $releaseDir $bin) -Destination $stagingDir
    }
    Copy-Item -Path (Join-Path $repoRoot "NOTICE") -Destination $stagingDir
    Copy-Item -Path (Join-Path $repoRoot "docs") -Destination $stagingDir -Recurse
    Copy-Item -Path (Join-Path $repoRoot "examples") -Destination $stagingDir -Recurse

    $buildInfo = @(
        "Sahne Windows x64 Distribution",
        "Revision: $Revision",
        "GeneratedUtc: $((Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ'))",
        "",
        "Binary SHA-256 Checksums:"
    )
    foreach ($bin in $requiredBins) {
        $binHash = (Get-FileHash (Join-Path $stagingDir $bin) -Algorithm SHA256).Hash.ToLowerInvariant()
        $buildInfo += "$binHash  $bin"
    }
    $buildInfo | Set-Content (Join-Path $stagingDir "BUILD-INFO.txt") -Encoding UTF8

    $zipName = "sahne-windows-x64-$Revision.zip"
    $zipPath = Join-Path $distPath $zipName
    Compress-Archive -Path "$stagingDir\*" -DestinationPath $zipPath -Force
    Remove-Item -Path $stagingDir -Recurse -Force

    $zipHash = (Get-FileHash $zipPath -Algorithm SHA256).Hash.ToLowerInvariant()
    "$zipHash  $zipName" | Set-Content (Join-Path $distPath "SHA256SUMS.txt") -Encoding UTF8

    Write-Host "Packaged $zipPath (SHA256: $zipHash)"
}
finally {
    Pop-Location
}
