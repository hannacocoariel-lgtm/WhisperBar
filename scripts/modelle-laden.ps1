$ErrorActionPreference = 'Stop'
$ProjectRoot = Split-Path -Parent $PSScriptRoot
$ModelDirectory = Join-Path $ProjectRoot 'models/asr'
$ModelName = 'ggml-large-v3-turbo-q5_0.bin'
$Destination = Join-Path $ModelDirectory $ModelName
$Partial = "$Destination.part"
$Revision = '98aa99a0a9db05ae2342309f5096248665f7cba3'
$ExpectedBytes = 574041195L
$ExpectedSha256 = '394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2'
$ModelUrl = "https://huggingface.co/ggerganov/whisper.cpp/resolve/$Revision/$ModelName"

New-Item -ItemType Directory -Force $ModelDirectory | Out-Null

function Test-ExpectedModel([string] $Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return $false }
    $item = Get-Item -LiteralPath $Path
    if ($item.Length -ne $ExpectedBytes) { return $false }
    $actual = (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
    return $actual -eq $ExpectedSha256
}

if (Test-ExpectedModel $Destination) {
    Write-Host "Modell bereits vorhanden und SHA-256-geprüft: $Destination"
    exit 0
}
if (Test-Path -LiteralPath $Destination) {
    Remove-Item -LiteralPath $Destination -Force
}

$Curl = Get-Command curl.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $Curl) {
    $Curl = Get-Command curl -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
}
if (-not $Curl) {
    throw 'curl/curl.exe als native Anwendung wurde nicht gefunden. Installiere curl oder starte PowerShell mit einer Umgebung, die curl im PATH enthält.'
}
Write-Host "Lade $ModelName von Hugging Face (574,041,195 Bytes, MIT) herunter. Ein vorhandener .part-Download wird fortgesetzt."
& $Curl.Source --fail --location --retry 8 --retry-all-errors --retry-delay 2 --continue-at - --output $Partial $ModelUrl
if ($LASTEXITCODE -ne 0) {
    throw "Download fehlgeschlagen (curl Exitcode $LASTEXITCODE). Die .part-Datei bleibt für die Fortsetzung erhalten."
}
if (-not (Test-ExpectedModel $Partial)) {
    $actualBytes = if (Test-Path -LiteralPath $Partial) { (Get-Item -LiteralPath $Partial).Length } else { 0 }
    $actualHash = if (Test-Path -LiteralPath $Partial) { (Get-FileHash -LiteralPath $Partial -Algorithm SHA256).Hash.ToLowerInvariant() } else { 'nicht vorhanden' }
    throw "Modellintegrität nicht bestätigt (Bytes=$actualBytes, SHA256=$actualHash). Die .part-Datei bleibt zur Fehleranalyse erhalten."
}
Move-Item -LiteralPath $Partial -Destination $Destination -Force

$InventoryPath = Join-Path $ProjectRoot 'models/models.json'
$inventory = Get-Content -LiteralPath $InventoryPath -Raw | ConvertFrom-Json
$entry = [pscustomobject]@{
    name = 'Whisper large-v3-turbo Q5_0'
    type = 'asr'
    repository = 'ggerganov/whisper.cpp'
    revision = $Revision
    file = "asr/$ModelName"
    size_bytes = $ExpectedBytes
    sha256 = $ExpectedSha256
    license = 'MIT'
    languages = @('de', 'en', 'es')
    status = 'downloaded-and-verified'
}
$inventory.models = @($inventory.models | Where-Object { $_.name -ne $entry.name }) + $entry
$inventory.note = 'Modell lokal gespeichert und per Dateigröße sowie SHA-256 verifiziert. Laufzeit und Genauigkeit auf der Zielhardware sind noch nicht gemessen.'
$inventory | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $InventoryPath -Encoding utf8
Write-Host "Modell SHA-256-geprüft: $Destination"
