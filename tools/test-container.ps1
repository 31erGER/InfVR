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
    # DEV-003/AK1: jedes Akzeptanzkriterium der umgesetzten Phasen hat einen Test.
    pwsh (Join-Path $PSScriptRoot 'check-ak.ps1')
}
exit $LASTEXITCODE
