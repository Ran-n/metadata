<#
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 20:04:28.701815
+ Revised: 	2026/11/29 20:09:33.879925
#>

<#
.SYNOPSIS
Installs, reinstalls and uninstalls a Windows installer silently, checking each step; run before any upload.

.DESCRIPTION
Installs into a scratch folder inside target\ with every task on (PATH and the desktop shortcut), then checks the
program, the installed-app record, both shortcuts, PATH and `metadata --version`; installs again over itself;
uninstalls and fails if anything is left. Refuses to run while metadata is really installed, since the record and the
shortcuts are per user and would be overwritten. Deletes nothing outside target\.

.PARAMETER Installer
The installer to test.
#>
param(
    [Parameter(Mandatory = $true)][string]$Installer
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$buildDir = Join-Path $root 'target'
$recordKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{732AAAB3-82D6-4558-BAF6-A447CD454CD0}_is1'
$startShortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'metadata.lnk'
$desktopShortcut = Join-Path ([Environment]::GetFolderPath('Desktop')) 'metadata.lnk'
$Installer = (Resolve-Path -LiteralPath $Installer).Path

$manifest = Get-Content -LiteralPath (Join-Path $root 'Cargo.toml') -Raw
if ($manifest -notmatch '(?ms)^\[package\].*?^version\s*=\s*"([^"]+)"') { throw 'Cargo.toml has no package version' }
$version = $Matches[1]

function Assert-That([bool]$Condition, [string]$What) {
    if (-not $Condition) { throw "FAILED: $What" }
    Write-Output "ok: $What"
}

function Get-UserPath {
    (Get-ItemProperty -LiteralPath 'HKCU:\Environment' -Name Path -ErrorAction SilentlyContinue).Path
}

function Test-PathNames([string]$Folder) {
    @((Get-UserPath) -split ';' | Where-Object { $_.TrimEnd('\') -ieq $Folder.TrimEnd('\') }).Count -gt 0
}

function Get-ShortcutTarget([string]$Link) {
    $shell = New-Object -ComObject WScript.Shell
    try { $shell.CreateShortcut($Link).TargetPath } finally { [void][Runtime.InteropServices.Marshal]::ReleaseComObject($shell) }
}

function Invoke-Quietly([string]$Program, [string[]]$Arguments) {
    $process = Start-Process -FilePath $Program -ArgumentList $Arguments -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "$Program exited with $($process.ExitCode)" }
}

function Install-Into([string]$Folder, [string]$Log) {
    Invoke-Quietly $Installer @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/DIR=`"$Folder`"",
        '/TASKS="addtopath,desktopicon"', "/LOG=`"$Log`"")
}

function Uninstall-Recorded([string]$Folder) {
    $record = Get-ItemProperty -LiteralPath $recordKey
    if ($record.UninstallString -notmatch '^"([^"]+)"') { throw "the record has no uninstaller: $($record.UninstallString)" }
    Invoke-Quietly $Matches[1] @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART')
    # the uninstaller copies itself to a temporary folder and finishes from there
    $deadline = (Get-Date).AddSeconds(60)
    while ((Test-Path -LiteralPath $Folder) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 250 }
}

function Remove-Scratch([string]$Folder) {
    $full = [IO.Path]::GetFullPath($Folder)
    if (-not $full.StartsWith($buildDir + '\', [StringComparison]::OrdinalIgnoreCase)) {
        throw "refusing to delete ${full}: it is outside $buildDir"
    }
    if (Test-Path -LiteralPath $full) { Remove-Item -LiteralPath $full -Recurse -Force }
}

foreach ($existing in @($recordKey, $startShortcut, $desktopShortcut)) {
    if (Test-Path -LiteralPath $existing) {
        throw "metadata is installed for this user ($existing exists): uninstall it before running this test"
    }
}

$scratch = Join-Path $buildDir "installer-test-$PID"
$app = Join-Path $scratch 'metadata'
Remove-Scratch $scratch
New-Item -ItemType Directory -Force -Path $scratch | Out-Null
$failed = $true
try {
    Install-Into $app (Join-Path $scratch 'install.log')
    $exe = Join-Path $app 'metadata.exe'
    Assert-That (Test-Path -LiteralPath $exe -PathType Leaf) "the program is at $exe"
    $record = Get-ItemProperty -LiteralPath $recordKey
    Assert-That ($record.DisplayName -eq 'metadata') "the installed-app record is named metadata ($($record.DisplayName))"
    Assert-That ($record.DisplayVersion -eq $version) "the record shows version $version ($($record.DisplayVersion))"
    Assert-That ($record.Publisher -eq 'Breren') "the record names Breren as publisher ($($record.Publisher))"
    Assert-That ($record.InstallLocation.TrimEnd('\') -ieq $app) "the record points at $app"
    foreach ($link in @($startShortcut, $desktopShortcut)) {
        Assert-That (Test-Path -LiteralPath $link) "the shortcut $link exists"
        Assert-That ((Get-ShortcutTarget $link) -ieq $exe) "$link opens $exe"
    }
    Assert-That (Test-PathNames $app) "PATH names $app"
    $answer = (& $exe --version | Out-String).Trim()
    Assert-That ($answer -eq "metadata $($record.DisplayVersion)") "metadata --version says the record's version ($answer)"

    Install-Into $app (Join-Path $scratch 'reinstall.log')
    Assert-That ((& $exe --version | Out-String).Trim() -eq "metadata $version") 'installing again over itself works'
    Assert-That (@((Get-UserPath) -split ';' | Where-Object { $_.TrimEnd('\') -ieq $app }).Count -eq 1) 'PATH names it once'

    Uninstall-Recorded $app
    Assert-That (-not (Test-Path -LiteralPath $app)) 'uninstalling removes the program folder'
    Assert-That (-not (Test-Path -LiteralPath $recordKey)) 'uninstalling removes the installed-app record'
    Assert-That (-not (Test-Path -LiteralPath $startShortcut)) 'uninstalling removes the Start menu shortcut'
    Assert-That (-not (Test-Path -LiteralPath $desktopShortcut)) 'uninstalling removes the desktop shortcut'
    Assert-That (-not (Test-PathNames $app)) 'uninstalling takes the folder off PATH'
    $failed = $false
} finally {
    if ($failed -and (Test-Path -LiteralPath $recordKey)) {
        Write-Output 'the test failed with metadata installed: uninstalling it'
        Uninstall-Recorded $app
    }
    Remove-Scratch $scratch
}
Write-Output "the installer $Installer passed"
