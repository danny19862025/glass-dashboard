<#
.SYNOPSIS
Renders the Microsoft Store screenshots (1920x1080 PNG) from docs/screenshots.
#>
param([string]$OutDir = (Join-Path (Split-Path $PSScriptRoot -Parent) "packaging\store-screenshots"))

$ErrorActionPreference = "Stop"
$edge = @("${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe", "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe") |
    Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $edge) { throw "Microsoft Edge not found." }

New-Item -ItemType Directory -Force $OutDir | Out-Null
$page = ([uri](Join-Path $PSScriptRoot "store-shots.html")).AbsoluteUri
$profile = Join-Path $env:TEMP "glass-store-shots-profile"
$shots = "home", "focus", "tasks", "calendar", "weather", "ai", "messages", "mail", "music", "layouts"
for ($i = 0; $i -lt $shots.Count; $i++) {
    $out = Join-Path $OutDir ("{0:D2}-{1}.png" -f ($i + 1), $shots[$i])
    if (Test-Path $out) { Remove-Item $out }
    # Edge logs harmless renderer warnings to stderr, so run it as a process instead of in the pipeline.
    $arguments = "--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1",
        "--window-size=1920,1080", "--user-data-dir=`"$profile`"", "--virtual-time-budget=5000",
        "--screenshot=`"$out`"", "`"$page#$($shots[$i])`""
    Start-Process -FilePath $edge -ArgumentList $arguments -Wait -WindowStyle Hidden
    if (-not (Test-Path $out)) { throw "Edge did not write $out" }
    Write-Host $out
}
