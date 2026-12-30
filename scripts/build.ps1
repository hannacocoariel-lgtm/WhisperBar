$ErrorActionPreference = 'Stop'
$ProjectRoot = Split-Path -Parent $PSScriptRoot
Set-Location $ProjectRoot

$Target = 'x86_64-pc-windows-gnu'
$Rustc = Get-Command rustc -ErrorAction SilentlyContinue
$Cargo = Get-Command cargo -ErrorAction SilentlyContinue
if (-not $Rustc -or -not $Cargo) {
    throw 'rustc oder cargo ist nicht im PATH. Starte PowerShell aus MSYS2 UCRT64 oder ergänze den passenden Rust-Pfad.'
}
$TargetLibdir = & rustc --print target-libdir --target $Target 2>$null
if ($LASTEXITCODE -ne 0 -or -not (Test-Path $TargetLibdir)) {
    throw "Rust-Standardbibliothek für $Target fehlt. Installiere das GNU-Target mit rustup target add $Target oder verwende ein MSYS2-Rust-Paket, das dieses Target mitliefert."
}
if (-not (Test-Path (Join-Path $ProjectRoot 'vendor'))) {
    throw 'vendor/ fehlt. Cargo-Abhängigkeiten zuerst in einer Entwicklungsumgebung vendoren; danach offline bauen.'
}
$VendorConfig = Join-Path $PSScriptRoot 'cargo-vendor-config.toml'
if (-not (Test-Path $VendorConfig)) { throw "Cargo-Konfiguration fehlt: $VendorConfig" }
$Icon = Join-Path $ProjectRoot 'assets/whisperbar-app-icon.ico'
if (-not (Test-Path $Icon)) { throw "Windows-Icon fehlt: $Icon" }
$Windres = Get-Command windres -ErrorAction SilentlyContinue
if (-not $Windres) { $Windres = Get-Command x86_64-w64-mingw32-windres -ErrorAction SilentlyContinue }
if (-not $Windres) { throw 'windres fehlt. Installiere das UCRT64-MinGW-Binutils-Paket; es wird zum Einbetten des EXE-Icons benötigt.' }

$OldWindres = $env:WINDRES
$OldEmbedIcon = $env:WHISPERBAR_EMBED_ICON
$env:WINDRES = $Windres.Source
$env:WHISPERBAR_EMBED_ICON = '1'
try {
    & cargo --config $VendorConfig build --workspace --release --target $Target --offline
    $BuildExitCode = $LASTEXITCODE
} finally {
    if ($null -eq $OldWindres) { Remove-Item Env:WINDRES -ErrorAction SilentlyContinue } else { $env:WINDRES = $OldWindres }
    if ($null -eq $OldEmbedIcon) { Remove-Item Env:WHISPERBAR_EMBED_ICON -ErrorAction SilentlyContinue } else { $env:WHISPERBAR_EMBED_ICON = $OldEmbedIcon }
}
if ($BuildExitCode -ne 0) { throw "Cargo-Build fehlgeschlagen (Exitcode $BuildExitCode)." }
$Binary = Join-Path $ProjectRoot "target/$Target/release/whisperbar.exe"
if (-not (Test-Path $Binary)) {
    throw "Build meldete Erfolg, aber die erwartete Datei fehlt: $Binary"
}
$AsrBinary = Join-Path $ProjectRoot "target/$Target/release/whisperbar-asr.exe"
if (-not (Test-Path $AsrBinary)) {
    throw "ASR-Worker-Build meldete Erfolg, aber die erwartete Datei fehlt: $AsrBinary"
}
New-Item -ItemType Directory -Force (Join-Path $ProjectRoot 'app') | Out-Null
Copy-Item $Binary (Join-Path $ProjectRoot 'app/whisperbar.exe') -Force
Copy-Item $AsrBinary (Join-Path $ProjectRoot 'app/whisperbar-asr.exe') -Force
Copy-Item (Join-Path $ProjectRoot 'assets/whisperbar-app-icon.png') (Join-Path $ProjectRoot 'app/whisperbar-app-icon.png') -Force
Write-Host "Erstellt: $(Join-Path $ProjectRoot 'app/whisperbar.exe')"
Write-Host "Erstellt: $(Join-Path $ProjectRoot 'app/whisperbar-asr.exe')"
