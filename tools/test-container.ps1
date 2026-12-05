# Baut die Container-Umgebung Stufe 1 und führt darin die Gesamtprüfung aus
# (DEV-005/AK1). Läuft unter Windows und Linux, braucht nur Docker und pwsh.
#
# Aufruf:  pwsh tools/test-container.ps1 [shell | <Befehl ...>]
#   ohne Argumente   fmt, clippy, build, Tests (tools/ci.sh)
#   shell            interaktive Shell im Container
#   <Befehl ...>     beliebiger Befehl im Container, z. B. cargo test -p deck-core
$ErrorActionPreference = 'Stop'
$root    = Split-Path -Parent $PSScriptRoot
$image   = 'vllm-deck-test:stage1'
$command = @($args | Where-Object { $_ -ne '--' })
$shell   = ($command.Count -eq 1 -and $command[0] -eq 'shell')

docker build --quiet -t $image -f (Join-Path $root 'container/stage1.Dockerfile') (Join-Path $root 'container') | Out-Null
if ($LASTEXITCODE -ne 0) { Write-Host 'FEHLER: Container-Image ließ sich nicht bauen'; exit 1 }

# Quellen werden eingebunden; Build-Verzeichnis und Cargo-Cache liegen in
# benannten Volumes, damit sie Läufe überdauern und nicht auf dem Host landen.
$runArgs = @(
    'run', '--rm', '--init',
    '-v', "${root}:/work/src",
    '-v', 'vllm-deck-target:/work/target',
    '-v', 'vllm-deck-cargo:/cargo-home'
)
if ($shell) {
    docker @runArgs -it $image bash
} elseif ($command.Count -gt 0) {
    docker @runArgs $image @command
} else {
    docker @runArgs $image bash tools/ci.sh
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    # Oberfläche: Typprüfung und Logik-Tests mit Node auf dem Rechner.
    $frontend = Join-Path $root 'frontend'
    if (-not (Test-Path (Join-Path $frontend 'node_modules'))) {
        npm --prefix $frontend ci --no-audit --no-fund 2>&1 | Out-Null
    }
    $check = npm --prefix $frontend run --silent check 2>&1
    if ($LASTEXITCODE -ne 0) { Write-Host 'FEHLER: Typprüfung der Oberfläche'; $check | Select-Object -Last 30; exit 1 }
    $ui = npm --prefix $frontend run --silent test 2>&1
    if ($LASTEXITCODE -ne 0) { Write-Host 'FEHLER: Tests der Oberfläche'; $ui | Select-Object -Last 40; exit 1 }
    $uiPassed = ($ui | Select-String -Pattern 'Tests\s+(\d+) passed' | Select-Object -First 1).Matches.Groups[1].Value
    Write-Host "OK: Oberfläche: Typprüfung, $uiPassed Tests bestanden"
    # DEV-003/AK1: jedes Akzeptanzkriterium der umgesetzten Phasen hat einen Test.
    pwsh (Join-Path $PSScriptRoot 'check-ak.ps1') -Phase 3
}
exit $LASTEXITCODE
