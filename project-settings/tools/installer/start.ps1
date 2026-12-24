# Starts the installed wsjt-rust without a console window. The Start menu entry and the install tool both
# start the program through this script, so both give it the same TLS files.
#
# Task: start the installed program
# Used by: the Start menu entry, project-settings/tools/install.py
param([string]$DataDirectory = (Join-Path $env:LOCALAPPDATA 'wsjt-rust'))
$ErrorActionPreference = 'Stop'

$start = New-Object System.Diagnostics.ProcessStartInfo
$start.FileName = Join-Path $PSScriptRoot 'wsjt-rust.exe'
$start.WorkingDirectory = $PSScriptRoot
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$certificate = Join-Path $DataDirectory 'server.pem'
$key = Join-Path $DataDirectory 'server.key.pem'
if ((Test-Path -LiteralPath $certificate) -and (Test-Path -LiteralPath $key)) {
    $start.EnvironmentVariables['WSJT_RUST_TLS_CERT'] = $certificate
    $start.EnvironmentVariables['WSJT_RUST_TLS_KEY'] = $key
}
[void][System.Diagnostics.Process]::Start($start)
