# Full local verification (Windows PowerShell): format, lint, tests, build.
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
function Run($cmd) { & $cmd[0] $cmd[1..($cmd.Length - 1)]; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE } }
Run @("cargo", "fmt", "--all", "--", "--check")
Run @("cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings")
Run @("cargo", "test", "--workspace")
Run @("cargo", "build", "--workspace")
if (Get-Command cargo-deny -ErrorAction SilentlyContinue) { Run @("cargo", "deny", "check") }
else { Write-Host "note: cargo-deny not installed, skipping license check" }
Write-Host "OK"
