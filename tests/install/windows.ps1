# Installs MOTH from its installer, starts it, updates it over itself and removes it.
# For a computer without MOTH, such as GitHub's: it uses the real install folder.
param([Parameter(Mandatory)] [string] $Installer)
$ErrorActionPreference = 'Stop'

$folder = Join-Path $env:LOCALAPPDATA 'MOTH'
$exe = Join-Path $folder 'moth.exe'
$shortcut = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\MOTH.lnk'
if (Test-Path $exe) { throw 'MOTH is already installed here' }

function Invoke-Setup([string] $Path, [string[]] $Arguments) {
    $process = Start-Process $Path $Arguments -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "$Path ended with $($process.ExitCode)" }
}

function Test-Start {
    $env:MOTH_HOME = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid())
    $process = Start-Process $exe -PassThru
    try {
        foreach ($i in 1..120) {
            $logs = Get-ChildItem "$env:MOTH_HOME\logs" -File -ErrorAction SilentlyContinue
            if ($logs | Select-String 'configuration loaded' -Quiet) { return }
            if ($process.HasExited) { throw "MOTH ended with $($process.ExitCode)" }
            Start-Sleep -Milliseconds 500
        }
        throw "MOTH's interface did not load"
    } finally {
        if (-not $process.HasExited) { Stop-Process $process -Force; $process.WaitForExit() }
        $env:MOTH_HOME = $null
    }
}

Invoke-Setup $Installer '/S'
if (-not (Test-Path $exe)) { throw 'moth.exe is missing' }
if (-not (Test-Path $shortcut)) { throw 'the Start menu entry is missing' }
$others = Get-ChildItem $folder -Recurse -File | Where-Object Name -notin 'moth.exe', 'uninstall.exe'
if ($others) { throw "unexpected files: $others" }
'ok    installs only MOTH, without an administrator'
Test-Start
'ok    starts'
Invoke-Setup $Installer '/S', '/UPDATE'
Test-Start
'ok    starts after an update'

# What the user has made must survive.
$config = Join-Path $env:APPDATA 'MOTH\config'
New-Item -ItemType Directory -Force $config | Out-Null
Set-Content "$config\settings.toml" '# kept'
Invoke-Setup (Join-Path $folder 'uninstall.exe') '/S'
foreach ($i in 1..60) { if (-not (Test-Path $exe)) { break }; Start-Sleep -Milliseconds 500 }
if ((Test-Path $exe) -or (Test-Path $shortcut)) { throw 'something was left behind' }
if (-not (Test-Path "$config\settings.toml")) { throw 'the configuration is gone' }
'ok    is removed, and keeps the configuration'
