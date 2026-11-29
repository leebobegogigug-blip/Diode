<#
.SYNOPSIS
  build.ps1 - Build standalone single-file diode-mux.exe (with embedded Diode bundle) for Windows corporate PCs.
  Requires Rust toolchain (cargo). Node.js is NOT required because web/dist is pre-bundled.
#>
[CmdletBinding()]
param(
    [switch]$SkipTests
)

$ErrorActionPreference = 'Stop'
$Here = Split-Path -Parent $MyInvocation.MyCommand.Path
Push-Location -LiteralPath $Here
try {
    if (-not $SkipTests) {
        Write-Host "[diode-mux] running cargo test..." -ForegroundColor Cyan
        cargo test
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    Write-Host "[diode-mux] building standalone target\release\diode-mux.exe..." -ForegroundColor Cyan
    cargo build --release
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $Exe = Join-Path $Here 'target\release\diode-mux.exe'
    & $Exe --bundle-info
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $SizeMB = [Math]::Round((Get-Item -LiteralPath $Exe).Length / 1MB, 2)
    Write-Host "[diode-mux] OK -> $Exe ($SizeMB MB, zero external DLL/runtime dependencies)" -ForegroundColor Green
} finally {
    Pop-Location
}
