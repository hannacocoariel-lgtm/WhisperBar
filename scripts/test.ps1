$ErrorActionPreference = 'Stop'
$ProjectRoot = Split-Path -Parent $PSScriptRoot
Set-Location $ProjectRoot
$VendorConfig = Join-Path $PSScriptRoot 'cargo-vendor-config.toml'
if (-not (Test-Path $VendorConfig)) { throw "Cargo-Konfiguration fehlt: $VendorConfig" }

cargo fmt --all -- --check
if ($LASTEXITCODE -ne 0) { throw "cargo fmt fehlgeschlagen (Exitcode $LASTEXITCODE)." }
& cargo --config $VendorConfig clippy --workspace --all-targets --offline -- -D warnings
if ($LASTEXITCODE -ne 0) { throw "cargo clippy fehlgeschlagen (Exitcode $LASTEXITCODE)." }
& cargo --config $VendorConfig test --workspace --offline
if ($LASTEXITCODE -ne 0) { throw "cargo test fehlgeschlagen (Exitcode $LASTEXITCODE)." }
