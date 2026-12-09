# The startup procedure of the installed station (harness/project/config.yaml, factory: install:
# startup): starts the station's scheduled task when it does not run, then reads the installed
# package's own station-probe.ps1 with its manifest until it passes. It never stops the station.
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools/deploy/startup.ps1 -Commit <40 hex>
# The installed package of the commit is <git common dir>\harness-parallel\resources\
# station-update\packages\<first 9 hex>\ (make_package.py); its manifest must name the commit.
# The probe runs every -PollSeconds (5) for at most -ReadySeconds (90); a probe that cannot run
# (its exit 2) ends the wait at once.
# Exit 0: STARTUP PASS, the station has started, runs the commit and answers (the probe's PASS
# line). 1: STARTUP FAIL, the probe's last line. 2: STARTUP ERROR, nothing started (no package
# of the commit, bad arguments, no scheduled task).
[CmdletBinding(PositionalBinding = $false)]
param([string]$Commit, [string]$Repo = 'D:\Github\wsjtx-rust', [int]$ReadySeconds = 90, [int]$PollSeconds = 5)
$ErrorActionPreference = 'Stop'; Set-StrictMode -Version Latest
$TaskName = 'WSTX Rust Station HB9BLA'

function Finish($code, $word, $why) { Write-Output "STARTUP $word $why"; exit $code }

try {
  if ($Commit -cnotmatch '^[0-9a-f]{40}$') { Finish 2 'ERROR' 'need -Commit <40 lowercase hex>' }
  $common = @(git -C $Repo rev-parse --path-format=absolute --git-common-dir)
  if ($LASTEXITCODE -ne 0 -or $common.Count -ne 1) { Finish 2 'ERROR' "$Repo is no git checkout" }
  $package = Join-Path ([string]$common[0]) ('harness-parallel\resources\station-update\packages\' + $Commit.Substring(0, 9))
  $manifest = Join-Path $package 'manifest.json'
  $probe = Join-Path $package 'deploy\tools\deploy\station-probe.ps1'
  $named = ''
  if (Test-Path -LiteralPath $manifest -PathType Leaf) {
    try { $named = [string]([IO.File]::ReadAllText($manifest) | ConvertFrom-Json).source_commit } catch { $named = '' }
  }
  if ($named -cne $Commit -or -not (Test-Path -LiteralPath $probe -PathType Leaf)) {
    Finish 2 'ERROR' "no installed package of $Commit at $package, nothing started"
  }
  if ([string](Get-ScheduledTask -TaskName $TaskName).State -ne 'Running') {
    Start-ScheduledTask -TaskName $TaskName
    Write-Output "  the task $TaskName is started"
  }
  $deadline = [DateTime]::UtcNow.AddSeconds($ReadySeconds)
  for (;;) {
    $out = @(& powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $probe -Manifest $manifest | ForEach-Object { [string]$_ })
    $rc = $LASTEXITCODE
    $last = if ($out.Count) { $out[-1] } else { "the probe said nothing (exit $rc)" }
    if ($rc -eq 0) { Finish 0 'PASS' $last }
    if ($rc -eq 2 -or [DateTime]::UtcNow -ge $deadline) {
      foreach ($line in $out) { Write-Output "  probe: $line" }
      Finish 1 'FAIL' $last
    }
    Start-Sleep -Seconds $PollSeconds
  }
} catch {
  Finish 2 'ERROR' "$($_.Exception.GetType().Name): $($_.Exception.Message)"
}
