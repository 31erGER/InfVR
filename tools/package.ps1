# Baut .deb und AppImage der Desktop-App und prüft sie Ende zu Ende (DIST-001, DIST-002,
# DIST-003, DIST-005/AK3, PROC-011/AK6, PROC-013, Speichermessung RES-001). Läuft unter Windows und
# Linux, braucht Docker, pwsh und Node (für die Oberfläche).
#
# Aufruf:  pwsh tools/package.ps1 [shell]
# Ergebnis: dist/vllm-deck_<version>_amd64.deb und dist/vllm-deck_<version>_amd64.AppImage
$ErrorActionPreference = 'Stop'
$root     = Split-Path -Parent $PSScriptRoot
$frontend = Join-Path $root 'frontend'
$shell    = ($args.Count -eq 1 -and $args[0] -eq 'shell')

if (-not (Test-Path (Join-Path $frontend 'node_modules'))) {
    npm --prefix $frontend ci --no-audit --no-fund 2>&1 | Out-Null
}
$build = npm --prefix $frontend run --silent build 2>&1
if ($LASTEXITCODE -ne 0) { Write-Host 'FEHLER: Build der Oberfläche'; $build | Select-Object -Last 30; exit 1 }

docker build --quiet -t vllm-deck-package -f (Join-Path $root 'container/package.Dockerfile') (Join-Path $root 'container') | Out-Null
if ($LASTEXITCODE -ne 0) { Write-Host 'FEHLER: Image für den Paketbau ließ sich nicht bauen'; exit 1 }

$runArgs = @(
    'run', '--rm', '--init',
    '-v', "${root}:/work/src",
    # eigenes Build-Verzeichnis: andere Systembibliotheken als Stufe 1
    '-v', 'vllm-deck-target-pkg:/work/target',
    '-v', 'vllm-deck-cargo:/cargo-home'
)
if ($shell) {
    docker @runArgs -it vllm-deck-package bash
    exit $LASTEXITCODE
}
docker @runArgs vllm-deck-package bash tools/package.sh
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# DIST-002/AK2: Start auf frischen Installationen der in der Spec benannten Distributionen
# (Debian/Ubuntu). Die Basis-Images bleiben unverändert; nur Xvfb kommt hinzu.
foreach ($base in 'debian:trixie', 'ubuntu:24.04') {
    docker run --rm --init -v "${root}:/src:ro" -w /src $base bash tools/fresh-start.sh
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
exit 0
