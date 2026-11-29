# verify-quota.ps1 — pstack-style verification for local runs and CI.
param(
    [string]$TargetDir = "$env:LOCALAPPDATA\Temp\quota-target",
    [switch]$SkipClippy
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $root

$env:CARGO_TARGET_DIR = $TargetDir

Write-Host "== build =="
cargo build --release -p quota-tray -p quota --locked
if (-not $?) { exit 1 }

$tray = Join-Path $TargetDir "release\quota-tray.exe"

Write-Host "== doctor =="
& $tray --doctor
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "== tests =="
cargo test --workspace --locked
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

if (-not $SkipClippy) {
    Write-Host "== clippy =="
    cargo clippy --workspace --all-targets --locked -- -D warnings
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

Write-Host "== bench-popup =="
$bench = Join-Path $env:TEMP "quota-bench-$(Get-Date -Format yyyyMMdd-HHmmss).txt"
& $tray --bench-popup $bench
Get-Content $bench

Write-Host "OK — see $bench"