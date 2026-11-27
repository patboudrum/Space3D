# Silent install / uninstall of the installer built by build.ps1, to prove it installs and cleans up.
# Does not start the application (no GPU on CI). Usage: ./packaging/windows/smoke.ps1 <setup.exe> [-RequireNotices]
param([Parameter(Mandatory)][string]$Setup, [switch]$RequireNotices)
$ErrorActionPreference = "Stop"
$dir = Join-Path $env:RUNNER_TEMP "Space3D-smoke"
if (-not $env:RUNNER_TEMP) { $dir = Join-Path $env:TEMP "Space3D-smoke" }
$key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Space3D"
function Check($ok, $what) { if (-not $ok) { throw "FAILED: $what" }; Write-Host "ok: $what" }

Start-Process $Setup -ArgumentList "/S", "/D=$dir" -Wait
foreach ($f in "space3d.exe", "LICENSE", "NOTICE", "uninstall.exe") { Check (Test-Path (Join-Path $dir $f)) "$f installed" }
if ($RequireNotices) { Check ((Get-Item (Join-Path $dir "THIRD_PARTY_LICENSES.txt")).Length -gt 100KB) "third-party notices installed" }
Check ((Get-Item (Join-Path $dir "space3d.exe")).Length -gt 1MB) "space3d.exe is a real binary"
Check (Test-Path $key) "uninstall entry registered"
Check (Test-Path (Join-Path ([Environment]::GetFolderPath("Programs")) "Space3D\Space3D.lnk")) "Start menu shortcut"

# `_?=` keeps the uninstaller in place so that -Wait really waits for it.
Start-Process (Join-Path $dir "uninstall.exe") -ArgumentList "/S", "_?=$dir" -Wait
Check (-not (Test-Path (Join-Path $dir "space3d.exe"))) "space3d.exe removed"
Check (-not (Test-Path $key)) "uninstall entry removed"
Check (-not (Test-Path (Join-Path ([Environment]::GetFolderPath("Programs")) "Space3D\Space3D.lnk"))) "Start menu shortcut removed"
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
Write-Host "OK"
