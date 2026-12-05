# Startet den Entwicklungsserver (DEV-001) in der Container-Umgebung Stufe 1.
# Der Port wird nur an die Loopback-Adresse des Rechners veröffentlicht (DEV-001/AK2);
# im Container muss der Server dafür an 0.0.0.0 lauschen.
# Daten (Presets, Register, Zwischenspeicher) liegen im Volume vllm-deck-devdata.
# Geheime Werte liegen nur im Speicher (der Container hat keinen Schlüsselbund).
#
# Aufruf:  pwsh tools/dev-server.ps1      dann im Ordner frontend: npm run dev
# Die simulierte Engine ist im Container unter /work/target/debug/mock-engine registrierbar.
$ErrorActionPreference = 'Stop'
$root  = Split-Path -Parent $PSScriptRoot
$image = 'vllm-deck-test:stage1'
docker build --quiet -t $image -f (Join-Path $root 'container/stage1.Dockerfile') (Join-Path $root 'container') | Out-Null
docker run --rm --init --name vllm-deck-dev -p 127.0.0.1:8787:8787 `
    -v "${root}:/work/src" -v 'vllm-deck-target:/work/target' -v 'vllm-deck-cargo:/cargo-home' `
    -v 'vllm-deck-devdata:/home/deck/.local' `
    $image bash -c 'cargo build -q --workspace --bins && exec /work/target/debug/vllm-deck-dev --listen 0.0.0.0:8787 --config-dir /home/deck/.local/config --cache-dir /home/deck/.local/cache --data-dir /home/deck/.local/data --runtime-dir /home/deck/.local/run --state-dir /home/deck/.local/state --secret-store memory --telemetry simulated'
