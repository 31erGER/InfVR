# Startet den Entwicklungsserver (DEV-001) in der Container-Umgebung Stufe 1.
# Der Port wird nur an die Loopback-Adresse des Rechners veröffentlicht (DEV-001/AK2);
# im Container muss der Server dafür an 0.0.0.0 lauschen.
# Daten (Presets, Register, Katalog, Zwischenspeicher) liegen im Volume infvr-devdata.
# Geheime Werte liegen nur im Speicher (der Container hat keinen Schlüsselbund).
#
# Aufruf:  pwsh tools/dev-server.ps1 [-Modelle <ordner>[,<ordner> …]] [-HfCache <ordner>]
#          danach im Ordner frontend: npm run dev
#
# Modellkatalog (MDL-003, MDL-004): Der Dienst sieht nur, was im Container liegt. Jeder
# Ordner aus -Modelle wird nur lesend unter /modelle/<name> eingehängt und lässt sich im
# Reiter „Modelle“ als Quelle hinterlegen oder einzeln aufnehmen. Der Hugging-Face-Cache
# des Rechners (Vorgabe ~/.cache/huggingface, falls vorhanden) wird nur lesend eingehängt
# und erscheint als eingebaute Quelle. Die simulierte Engine ist unter
# /work/target/debug/mock-engine registrierbar.
param(
    [string[]]$Modelle = @(),
    [string]$HfCache = ''
)
$ErrorActionPreference = 'Stop'
$root  = Split-Path -Parent $PSScriptRoot
$image = 'infvr-test:stage1'
docker build --quiet -t $image -f (Join-Path $root 'container/stage1.Dockerfile') (Join-Path $root 'container') | Out-Null

$mounts = @()
foreach ($dir in $Modelle) {
    $full = (Resolve-Path $dir).Path
    $name = Split-Path -Leaf $full
    $mounts += @('-v', "${full}:/modelle/${name}:ro")
    Write-Host "Modellordner $full -> /modelle/$name (nur lesend)"
}
if (-not $HfCache) {
    $default = Join-Path $HOME '.cache/huggingface'
    if (Test-Path $default) { $HfCache = $default }
}
if ($HfCache) {
    $full = (Resolve-Path $HfCache).Path
    $mounts += @('-v', "${full}:/home/infvr/.cache/huggingface:ro")
    Write-Host "Hugging-Face-Cache $full -> /home/infvr/.cache/huggingface (nur lesend)"
}

# Ein vorheriger Entwicklungsserver (z. B. nach abgebrochener Sitzung) wird ersetzt.
if (docker ps -q --filter name=^infvr-dev$) {
    docker stop infvr-dev | Out-Null
    Write-Host 'Vorherigen Entwicklungsserver beendet'
}
docker run --rm --init --name infvr-dev -p 127.0.0.1:8787:8787 `
    -v "${root}:/work/src" -v 'infvr-target:/work/target' -v 'infvr-cargo:/cargo-home' `
    -v 'infvr-devdata:/home/infvr/.local' @mounts `
    $image bash -c 'cargo build -q --workspace --bins && exec /work/target/debug/infvr-dev --listen 0.0.0.0:8787 --config-dir /home/infvr/.local/config --cache-dir /home/infvr/.local/cache --data-dir /home/infvr/.local/data --runtime-dir /home/infvr/.local/run --state-dir /home/infvr/.local/state --secret-store memory --telemetry simulated'
