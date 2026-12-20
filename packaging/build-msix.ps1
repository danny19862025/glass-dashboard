<#
.SYNOPSIS
Builds the Microsoft Store (MSIX) package of Glass from the release exe.

.DESCRIPTION
IdentityName, Publisher and PublisherDisplayName must be copied exactly from
Partner Center > your app > Product management > Product identity. The defaults
only work for installing on this PC to test; the Store rejects them.

The package is left unsigned: the Store signs it when you upload it.

.EXAMPLE
./packaging/build-msix.ps1 -Register
Builds and installs a test copy on this PC (needs Developer Mode).

.EXAMPLE
./packaging/build-msix.ps1 -IdentityName "12345YourName.GlassSidebar" -Publisher "CN=00000000-0000-0000-0000-000000000000" -PublisherDisplayName "Your Name" -DisplayName "Glass Sidebar"
Builds the package to upload.
#>
param(
    [string]$IdentityName = "GlassSidebar.LocalTest",
    [string]$Publisher = "CN=Glass Local Test",
    [string]$PublisherDisplayName = "Glass (local test)",
    [string]$DisplayName = "Glass",
    [string]$Exe,
    [string]$OutDir = (Join-Path $env:TEMP "glass-msix"),
    [switch]$Register
)

$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent

function Invoke-Tool([string]$Path, [string[]]$Arguments) {
    & $Path @Arguments | Out-Host
    if ($LASTEXITCODE -ne 0) { throw "$(Split-Path $Path -Leaf) failed with exit code $LASTEXITCODE" }
}

# The Store needs four version parts with the last one 0, so 0.1.4 becomes 0.1.4.0.
$cargo = Get-Content (Join-Path $root "Cargo.toml") -Raw
if ($cargo -notmatch '(?m)^version = "(\d+)\.(\d+)\.(\d+)"') { throw "No version found in Cargo.toml" }
$version = "$($Matches[1]).$($Matches[2]).$($Matches[3]).0"

if (-not $Exe) {
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root "target" }
    $Exe = Join-Path $target "release\glass-dashboard.exe"
}
if (-not (Test-Path $Exe)) { throw "No exe at $Exe. Run 'cargo build --release' first, or pass -Exe." }

$sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\makeappx.exe" -ErrorAction SilentlyContinue |
    Sort-Object { [version]($_.Directory.Parent.Name) } | Select-Object -Last 1
if (-not $sdk) { throw "makeappx.exe not found. Install the Windows SDK (it comes with Visual Studio's C++ tools)." }
$makeappx = $sdk.FullName
$makepri = Join-Path $sdk.DirectoryName "makepri.exe"

$layout = Join-Path $OutDir "layout"
if (Test-Path $layout) { Remove-Item $layout -Recurse -Force }
New-Item -ItemType Directory -Force (Join-Path $layout "Assets") | Out-Null
Copy-Item $Exe (Join-Path $layout "Glass.exe")
Copy-Item (Join-Path $PSScriptRoot "Assets\*") (Join-Path $layout "Assets")

$escape = { param($text) [System.Security.SecurityElement]::Escape($text) }
$manifest = (Get-Content (Join-Path $PSScriptRoot "AppxManifest.xml") -Raw).
    Replace("{{IDENTITY_NAME}}", (& $escape $IdentityName)).
    Replace("{{PUBLISHER}}", (& $escape $Publisher)).
    Replace("{{PUBLISHER_DISPLAY_NAME}}", (& $escape $PublisherDisplayName)).
    Replace("{{DISPLAY_NAME}}", (& $escape $DisplayName)).
    Replace("{{VERSION}}", $version)
$manifestPath = Join-Path $layout "AppxManifest.xml"
Set-Content -Path $manifestPath -Value $manifest -Encoding utf8

# resources.pri lets Windows pick each logo's scale-100/200 or targetsize variant.
$priConfig = Join-Path $OutDir "priconfig.xml"
Invoke-Tool $makepri @("createconfig", "/cf", $priConfig, "/dq", "en-US", "/pv", "10.0.0", "/o")
# The default config splits scale-200 logos into a separate resources.scale-200.pri meant
# for resource packs; a single .msix needs every variant in one resources.pri.
[xml]$config = Get-Content $priConfig -Raw
foreach ($node in @($config.SelectNodes("//packaging"))) { [void]$node.ParentNode.RemoveChild($node) }
$config.Save($priConfig)
Invoke-Tool $makepri @("new", "/pr", $layout, "/cf", $priConfig, "/mn", $manifestPath, "/of", (Join-Path $layout "resources.pri"), "/o")

$package = Join-Path $OutDir "Glass_${version}_x64.msix"
Invoke-Tool $makeappx @("pack", "/d", $layout, "/p", $package, "/o")

if ($Register) {
    Add-AppxPackage -Register $manifestPath
    Write-Host "Installed a test copy from $layout. Remove it with: Get-AppxPackage $IdentityName | Remove-AppxPackage"
}
Write-Host "Package: $package"
