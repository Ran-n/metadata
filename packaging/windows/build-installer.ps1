<#
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 20:04:28.453361
+ Revised: 	2026/11/29 20:09:33.627590
#>

<#
.SYNOPSIS
Builds the Windows installer, dist\metadata-<version>-<target>-setup.exe, from a release build of metadata.exe.

.DESCRIPTION
The version comes from Cargo.toml and the file name from `metadata-sign asset-name <target> setup`, the one place
release names are made. Needs Inno Setup 6 (https://jrsoftware.org/isdl.php, or `winget install JRSoftware.InnoSetup`).

.PARAMETER Target
windows-x86_64 (the default) or windows-aarch64.

.PARAMETER Binary
The release build to install; by default target\<rust target>\release\metadata.exe.

.PARAMETER OutDir
Where the installer goes; dist\ by default.
#>
param(
    [ValidateSet('windows-x86_64', 'windows-aarch64')]
    [string]$Target = 'windows-x86_64',
    [string]$Binary = '',
    [string]$OutDir = ''
)

$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
$rustTarget = @{ 'windows-x86_64' = 'x86_64-pc-windows-msvc'; 'windows-aarch64' = 'aarch64-pc-windows-msvc' }[$Target]
if (-not $Binary) { $Binary = Join-Path $root "target\$rustTarget\release\metadata.exe" }
if (-not $OutDir) { $OutDir = Join-Path $root 'dist' }
if (-not (Test-Path -LiteralPath $Binary -PathType Leaf)) {
    throw "No program at ${Binary}: build it first with METADATA_RELEASE_TARGET=$Target cargo build --release --locked --target $rustTarget"
}

$manifest = Get-Content -LiteralPath (Join-Path $root 'Cargo.toml') -Raw
if ($manifest -notmatch '(?ms)^\[package\].*?^version\s*=\s*"([^"]+)"') { throw 'Cargo.toml has no package version' }
$version = $Matches[1]

Push-Location $root
try {
    $setupName = (& cargo run --quiet --locked --release --bin metadata-sign -- asset-name $Target setup)
    if ($LASTEXITCODE -ne 0 -or -not $setupName) { throw 'metadata-sign asset-name failed' }
} finally {
    Pop-Location
}
$setupName = $setupName.Trim()
if (-not $setupName.StartsWith("metadata-$version-")) { throw "metadata-sign names $setupName, not version $version" }

$iscc = (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source
if (-not $iscc) {
    $iscc = @(
        (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'),
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe')
    ) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
}
if (-not $iscc) { throw 'Inno Setup 6 is not installed: winget install JRSoftware.InnoSetup (or choco install innosetup)' }

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path
$baseName = [IO.Path]::GetFileNameWithoutExtension($setupName)
& $iscc /Q "/DAppVersion=$version" "/DTarget=$Target" "/DSourceExe=$((Resolve-Path -LiteralPath $Binary).Path)" `
    "/DOutputName=$baseName" "/DOutputFolder=$OutDir" (Join-Path $PSScriptRoot 'metadata.iss')
if ($LASTEXITCODE -ne 0) { throw "Inno Setup failed with exit code $LASTEXITCODE" }

$installer = Join-Path $OutDir $setupName
if (-not (Test-Path -LiteralPath $installer -PathType Leaf)) { throw "Inno Setup didn't write $installer" }
Write-Output $installer
