# Removes the installed wsjt-rust: the program, its previous version, its Start menu entry and its entry under
# "Installed apps". The operator's settings, his log of each callsign, Logs and TLS files stay.
#
# Task: uninstall the program
# Used by: "Installed apps"
param(
    [string]$StartMenuEntry = (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\wsjt-rust.lnk'),
    [string]$AppEntry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\wsjt-rust',
    [string]$Record = (Join-Path $env:LOCALAPPDATA 'wsjt-rust\Install\record.json'),
    [switch]$Quiet
)
$ErrorActionPreference = 'Stop'

function Stop-Uninstall([string]$Reason) {
    Write-Output $Reason
    if (-not $Quiet) {
        [void](New-Object -ComObject WScript.Shell).Popup($Reason, 0, 'wsjt-rust', 48)
    }
    exit 1
}

$program = Join-Path $PSScriptRoot 'wsjt-rust.exe'
if (Get-Process -Name 'wsjt-rust' -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $program }) {
    Stop-Uninstall 'wsjt-rust runs. Close it, then uninstall it.'
}
if ((Test-Path -LiteralPath $Record) -and (Get-Content -LiteralPath $Record -Raw | ConvertFrom-Json).install) {
    Stop-Uninstall 'An install of wsjt-rust is not finished. Uninstall it after the next install has ended.'
}

Set-Location -LiteralPath $env:TEMP
foreach ($folder in $PSScriptRoot, (Join-Path $PSScriptRoot 'previous')) {
    $version = Join-Path $folder 'version.json'
    if (-not (Test-Path -LiteralPath $version)) { continue }
    $named = (Get-Content -LiteralPath $version -Raw | ConvertFrom-Json).files | Split-Path -Leaf
    # The program goes first: where Windows still holds it, nothing else is removed. version.json goes last.
    foreach ($name in @('wsjt-rust.exe', 'wsjt-rust.exe.new') + $named + 'version.json') {
        $file = Join-Path $folder $name
        if (Test-Path -LiteralPath $file) { Remove-Item -LiteralPath $file -Force }
    }
}
foreach ($folder in (Join-Path $PSScriptRoot 'previous'), $PSScriptRoot) {
    if ((Test-Path -LiteralPath $folder) -and -not (Get-ChildItem -LiteralPath $folder -Force)) {
        Remove-Item -LiteralPath $folder
    }
}
if (Test-Path -LiteralPath $StartMenuEntry) { Remove-Item -LiteralPath $StartMenuEntry -Force }
if (Test-Path -LiteralPath $AppEntry) { Remove-Item -LiteralPath $AppEntry -Recurse -Force }
Write-Output 'wsjt-rust is uninstalled. Your settings and your logs stay.'
