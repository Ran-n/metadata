<#
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 20:04:28.701815
+ Revised: 	2026/12/24 19:29:55.035915
#>

<#
.SYNOPSIS
Installs, reinstalls and uninstalls a Windows installer silently, checking each step; run before any upload.

.DESCRIPTION
Installs for this user alone into a scratch folder inside target\ with every task on (PATH and the desktop shortcut),
then checks the program, the installed-app record, both shortcuts, PATH and `metadata --version`; installs again over
itself without naming the mode, which must stay; uninstalls and fails if anything is left, or if PATH isn't exactly
what it was. With administrator rights it then does the same as a new user would, naming no mode: that installs for
all users, into Program Files. Refuses to run while metadata is really installed, since its record, shortcuts and PATH
would be overwritten. Deletes nothing outside target\ but through the uninstaller.

.PARAMETER Installer
The installer to test.
#>
param(
    [Parameter(Mandatory = $true)][string]$Installer
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$buildDir = Join-Path $root 'target'
$recordPath = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{732AAAB3-82D6-4558-BAF6-A447CD454CD0}_is1'
# where each mode writes: the installed-app record, the shortcuts and PATH
$oneUser = @{
    Name = 'one user'
    Record = "HKCU:\$recordPath"
    Shortcuts = @((Join-Path ([Environment]::GetFolderPath('Programs')) 'metadata.lnk'),
        (Join-Path ([Environment]::GetFolderPath('Desktop')) 'metadata.lnk'))
    Hive = [Microsoft.Win32.Registry]::CurrentUser
    Environment = 'Environment'
}
$allUsers = @{
    Name = 'all users'
    Record = "HKLM:\$recordPath"
    Shortcuts = @((Join-Path ([Environment]::GetFolderPath('CommonPrograms')) 'metadata.lnk'),
        (Join-Path ([Environment]::GetFolderPath('CommonDesktopDirectory')) 'metadata.lnk'))
    Hive = [Microsoft.Win32.Registry]::LocalMachine
    Environment = 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment'
}
$Installer = (Resolve-Path -LiteralPath $Installer).Path

$manifest = Get-Content -LiteralPath (Join-Path $root 'Cargo.toml') -Raw
if ($manifest -notmatch '(?ms)^\[package\].*?^version\s*=\s*"([^"]+)"') { throw 'Cargo.toml has no package version' }
$version = $Matches[1]

function Assert-That([bool]$Condition, [string]$What) {
    if (-not $Condition) { throw "FAILED: $What" }
    Write-Output "ok: $What"
}

# PATH as it is stored, variables not expanded, and its type.
function Get-StoredPath($Mode) {
    $key = $Mode.Hive.OpenSubKey($Mode.Environment)
    try {
        $value = $key.GetValue('Path', $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
        $kind = if ($null -eq $value) { 'none' } else { $key.GetValueKind('Path') }
        @{ Value = [string]$value; Text = "$kind $value" }
    } finally { $key.Dispose() }
}

function Measure-PathEntry($Mode, [string]$Folder) {
    @((Get-StoredPath $Mode).Value -split ';' | Where-Object { $_.TrimEnd('\') -ieq $Folder }).Count
}

function Get-ShortcutTarget([string]$Link) {
    $shell = New-Object -ComObject WScript.Shell
    try { $shell.CreateShortcut($Link).TargetPath } finally { [void][Runtime.InteropServices.Marshal]::ReleaseComObject($shell) }
}

function Invoke-Quietly([string]$Program, [string[]]$Arguments) {
    $process = Start-Process -FilePath $Program -ArgumentList $Arguments -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "$Program exited with $($process.ExitCode)" }
}

function Install-Quietly([string]$Log, [string[]]$Options) {
    Invoke-Quietly $Installer (@('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/TASKS="addtopath,desktopicon"',
        "/LOG=`"$Log`"") + $Options)
}

function Uninstall-Recorded($Mode, [string]$Folder) {
    $record = Get-ItemProperty -LiteralPath $Mode.Record
    if ($record.UninstallString -notmatch '^"([^"]+)"') { throw "the record has no uninstaller: $($record.UninstallString)" }
    Invoke-Quietly $Matches[1] @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART')
    # the uninstaller copies itself to a temporary folder and finishes from there
    $deadline = (Get-Date).AddSeconds(60)
    while ((Test-Path -LiteralPath $Folder) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 250 }
}

function Test-Installed($Mode, $Other, [string]$Folder) {
    $exe = Join-Path $Folder 'metadata.exe'
    Assert-That (Test-Path -LiteralPath $exe -PathType Leaf) "the program is at $exe"
    $record = Get-ItemProperty -LiteralPath $Mode.Record
    Assert-That ($record.DisplayName -eq 'metadata') "the installed-app record is named metadata ($($record.DisplayName))"
    Assert-That ($record.DisplayVersion -eq $version) "the record shows version $version ($($record.DisplayVersion))"
    Assert-That ($record.Publisher -eq 'Breren') "the record names Breren as publisher ($($record.Publisher))"
    Assert-That ($record.InstallLocation.TrimEnd('\') -ieq $Folder) "the record points at $Folder"
    Assert-That (-not (Test-Path -LiteralPath $Other.Record)) "there is no record for $($Other.Name)"
    foreach ($link in $Mode.Shortcuts) {
        Assert-That (Test-Path -LiteralPath $link) "the shortcut $link exists"
        Assert-That ((Get-ShortcutTarget $link) -ieq $exe) "$link opens $exe"
    }
    Assert-That ((Measure-PathEntry $Mode $Folder) -eq 1) "the PATH of $($Mode.Name) names $Folder once"
    $answer = (& $exe --version | Out-String).Trim()
    Assert-That ($answer -eq "metadata $version") "metadata --version says the record's version ($answer)"
}

# Installs with $First, again with $Again, and uninstalls, in the mode those options should give.
function Test-Mode($Mode, $Other, [string]$Folder, [string[]]$First, [string[]]$Again) {
    Write-Output "for $($Mode.Name), into ${Folder}:"
    $before = (Get-StoredPath $Mode).Text
    $otherBefore = (Get-StoredPath $Other).Text
    $done = $false
    try {
        Install-Quietly (Join-Path $scratch 'install.log') $First
        Test-Installed $Mode $Other $Folder
        Install-Quietly (Join-Path $scratch 'reinstall.log') $Again
        Test-Installed $Mode $Other $Folder
        Write-Output 'ok: installing again over itself works'
        Assert-That ((Get-StoredPath $Other).Text -ceq $otherBefore) "the PATH of $($Other.Name) is untouched"

        # what an update leaves until Windows restarts goes with the program
        Set-Content -LiteralPath (Join-Path $Folder '.metadata.exe.old-1234') -Value 'the old program'
        Uninstall-Recorded $Mode $Folder
        Assert-That (-not (Test-Path -LiteralPath $Folder)) 'uninstalling removes the program folder'
        foreach ($left in @($Mode.Record) + $Mode.Shortcuts) {
            Assert-That (-not (Test-Path -LiteralPath $left)) "uninstalling removes $left"
        }
        $kept = (Get-StoredPath $Mode).Text
        Assert-That ($kept -ceq $before -or ($before -eq 'none ' -and $kept -eq 'ExpandString ')) 'PATH is exactly what it was'
        $done = $true
    } finally {
        foreach ($installed in @($Mode, $Other)) {
            if (-not $done -and (Test-Path -LiteralPath $installed.Record)) {
                Write-Output 'the test failed with metadata installed: uninstalling it'
                Uninstall-Recorded $installed (Get-ItemProperty -LiteralPath $installed.Record).InstallLocation
            }
        }
    }
}

function Remove-Scratch([string]$Folder) {
    $full = [IO.Path]::GetFullPath($Folder)
    if (-not $full.StartsWith($buildDir + '\', [StringComparison]::OrdinalIgnoreCase)) {
        throw "refusing to delete ${full}: it is outside $buildDir"
    }
    if (Test-Path -LiteralPath $full) { Remove-Item -LiteralPath $full -Recurse -Force }
}

$programFolder = Join-Path $env:ProgramFiles 'metadata'
foreach ($existing in @($oneUser.Record, $allUsers.Record, $programFolder) + $oneUser.Shortcuts + $allUsers.Shortcuts) {
    if (Test-Path -LiteralPath $existing) {
        throw "metadata is installed ($existing exists): uninstall it before running this test"
    }
}

$scratch = Join-Path $buildDir "installer-test-$PID"
$app = Join-Path $scratch 'metadata'
Remove-Scratch $scratch
New-Item -ItemType Directory -Force -Path $scratch | Out-Null
try {
    $into = "/DIR=`"$app`""
    Test-Mode $oneUser $allUsers $app @('/CURRENTUSER', $into) @()
    $me = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
    if ($me.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        Test-Mode $allUsers $oneUser $programFolder @() @()
    } else {
        Write-Warning 'the installation for all users was not tested: it needs administrator rights'
    }
} finally {
    Remove-Scratch $scratch
}
Write-Output "the installer $Installer passed"
