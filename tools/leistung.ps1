# Leistungsziele (DIST-006/AK1, AK2): misst die Grenzwerte der Einzelanforderungen und lässt den
# Lauf scheitern, wenn einer überschritten ist (AK1, AK2).
#
#   FLAG-003/AK2  Suche über mehr als 100 Flags      < 16 ms je Eingabe   (Oberfläche, Node)
#   ENG-011/AK1   Schema aus dem Zwischenspeicher    < 50 ms              (Container Stufe 1)
#   TERM-001/AK1  Bündelung der Ausgabe              Takt 50 ms           (Container Stufe 1)
#   RES-001/AK2   Wachstum durch Ausgabe, Startzeit  im Paketbau          (tools/package.ps1)
#
# Aufruf:  pwsh tools/leistung.ps1 [-Bericht <datei>]
# Erfolg: Tabelle der Messwerte. Fehler: die gescheiterte Messung, Exit-Code 1.
param([string]$Bericht = '')

$ErrorActionPreference = 'Stop'
$root     = Split-Path -Parent $PSScriptRoot
$frontend = Join-Path $root 'frontend'
$lines    = [System.Collections.Generic.List[string]]::new()
$failed   = $false

function Add-Measurements([string]$name, [object[]]$output, [int]$code) {
    $found = @($output | ForEach-Object { "$_" } | Select-String -Pattern 'MESSUNG (.*)$' | ForEach-Object { $_.Matches[0].Groups[1].Value })
    if ($code -ne 0 -or $found.Count -eq 0) {
        Write-Host "FEHLER: Messung $name überschreitet ihren Grenzwert oder lief nicht"
        $output | Select-Object -Last 25 | ForEach-Object { Write-Host $_ }
        $script:failed = $true
    }
    foreach ($f in $found) { $script:lines.Add($f) }
}

# Container Stufe 1: Zwischenspeicher und Bündelung
$runArgs = @('run', '--rm', '--init', '-v', "${root}:/work/src", '-v', 'vllm-deck-target:/work/target', '-v', 'vllm-deck-cargo:/cargo-home', 'vllm-deck-test:stage1')
$out = docker @runArgs cargo test -q -p deck-adapters --test engines eng_011 -- --nocapture 2>&1
Add-Measurements 'ENG-011/AK1' $out $LASTEXITCODE
$out = docker @runArgs bash -c 'cargo build -q --workspace --bins && cargo test -q -p deck-daemon --test phase2 term_001 -- --nocapture' 2>&1
Add-Measurements 'TERM-001/AK1' $out $LASTEXITCODE

# Oberfläche: Suche
Push-Location $frontend
try {
    $out = npx vitest run src/lib/params.test.ts --project entwicklung -t 'FLAG-003/AK2' --reporter=verbose 2>&1
    $code = $LASTEXITCODE
} finally { Pop-Location }
Add-Measurements 'FLAG-003/AK2' $out $code

if ($Bericht) {
    $kopf = "Leistungsziele (DIST-006), gemessen $(Get-Date -Format 'yyyy-MM-dd HH:mm')"
    @($kopf) + ($lines | ForEach-Object { "  $_" }) | Set-Content -Path $Bericht -Encoding utf8
}
if ($failed) { exit 1 }
Write-Host 'OK: Leistungsziele eingehalten'
$lines | ForEach-Object { Write-Host "  $_" }
exit 0
