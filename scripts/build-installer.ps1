# Builds target\installer\quota-setup-x64.exe: cargo build --release, then Inno Setup.
# Needs Inno Setup 6 (winget install JRSoftware.InnoSetup).
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent

& "$PSScriptRoot\cargo.cmd" build --release --workspace --locked
if ($LASTEXITCODE) { exit $LASTEXITCODE }

$version = (Select-String -Path "$root\Cargo.toml" -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$bin = if ($env:CARGO_TARGET_DIR) { (Resolve-Path $env:CARGO_TARGET_DIR).Path + '\release' } else { "$root\target\release" }

$iscc = (Get-Command iscc -ErrorAction SilentlyContinue).Source
if (-not $iscc) {
    $iscc = @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe") |
        Where-Object { Test-Path $_ } | Select-Object -First 1
}
if (-not $iscc) { throw 'ISCC.exe not found. Install Inno Setup 6: winget install JRSoftware.InnoSetup' }

& $iscc /Qp "/DAppVersion=$version" "/DBinDir=$bin" "$root\packaging\quota.iss"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
Get-Item "$root\target\installer\quota-setup-x64.exe" | Select-Object Name, Length, LastWriteTime
