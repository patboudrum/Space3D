# Builds the Windows installer: release build of space3d.exe, then NSIS (packaging/windows/space3d.nsi).
# Usage:  ./packaging/windows/build.ps1 [-OidnDir <folder with the Intel OIDN DLLs>] [-SkipBuild] [-RequireNotices]
# Output: out/Space3D-<version>-setup.exe  (git-ignored)
param(
    [string]$OidnDir = "",
    [switch]$SkipBuild,
    [switch]$RequireNotices
)
$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
Set-Location $root

# Version = [workspace.package] version of Cargo.toml (one source of truth).
$version = (Select-String -Path "Cargo.toml" -Pattern '^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"' |
    Select-Object -First 1).Matches[0].Groups[1].Value
if (-not $version) { throw "workspace version not found in Cargo.toml" }

if (-not $SkipBuild) {
    # Static C runtime: Windows 11 does not ship the VC++ redistributable, so the exe must not need it.
    $env:RUSTFLAGS = "-C target-feature=+crt-static"
    cargo build --release -p space3d-app
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
$exe = Join-Path $root "target\release\space3d.exe"
if (-not (Test-Path $exe)) { throw "$exe not found (run without -SkipBuild)" }

$makensis = (Get-Command makensis -ErrorAction SilentlyContinue).Source
if (-not $makensis) {
    $makensis = @("${env:ProgramFiles(x86)}\NSIS\makensis.exe", "$env:ProgramFiles\NSIS\makensis.exe") |
        Where-Object { Test-Path $_ } | Select-Object -First 1
}
if (-not $makensis) { throw "makensis not found: install NSIS (choco install nsis, or https://nsis.sourceforge.io)" }

$out = Join-Path $root "out"
New-Item -ItemType Directory -Force $out | Out-Null
$setup = Join-Path $out "Space3D-$version-setup.exe"
$defs = @("/DVERSION=$version", "/DEXE=$exe", "/DROOT=$root", "/DOUTFILE=$setup")
# Third-party notices (./scripts/notices.sh, run on Linux in CI); -RequireNotices (release) refuses to build without them.
$notices = Join-Path $out "THIRD_PARTY_LICENSES.txt"
if (Test-Path $notices) { $defs += "/DNOTICES=$notices" }
elseif ($RequireNotices) { throw "$notices not found: run ./scripts/notices.sh first" }
if ($OidnDir) {
    if (-not (Test-Path (Join-Path $OidnDir "OpenImageDenoise.dll"))) { throw "OpenImageDenoise.dll not found in $OidnDir" }
    $defs += "/DOIDN_DIR=$((Resolve-Path $OidnDir).Path)"
}
& $makensis /V2 @defs (Join-Path $PSScriptRoot "space3d.nsi")
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Write-Host "OK: $setup"
