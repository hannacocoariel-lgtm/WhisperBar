$ErrorActionPreference = 'Stop'
$ProjectRoot = Split-Path -Parent $PSScriptRoot
Set-Location $ProjectRoot

if ($env:MSYSTEM -ne 'UCRT64') {
    Write-Warning 'Empfohlen: MSYS2 UCRT64-Terminal verwenden (MSYSTEM=UCRT64).'
}
if (-not (Get-Command rustup -ErrorAction SilentlyContinue)) {
    throw 'rustup wurde nicht gefunden. Rust muss in dieser Shell verfügbar sein.'
}
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw 'cargo wurde nicht gefunden.'
}

rustup target add x86_64-pc-windows-gnu
Write-Host 'Rust GNU-Target vorhanden. Dieser Setup-Schritt installiert weder MSVC noch Visual Studio.'
Write-Host 'Im aktuellen Entwicklungsstand werden Engines/Modelle noch nicht installiert.'
