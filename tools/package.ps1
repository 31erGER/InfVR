# Release-Kette: Leistungsziele messen, .deb und AppImage der Desktop-App bauen und Ende
# zu Ende prüfen (DIST-001, DIST-002, DIST-003, DIST-005, DIST-006, PROC-011/AK6, PROC-013,
# RES-001/AK2, AK3). Läuft unter Windows und Linux, braucht Docker, pwsh und Node.
#
# Aufruf:  pwsh tools/package.ps1 [shell]
# Ergebnis in dist/: vllm-deck_<version>_amd64.deb, vllm-deck_<version>_amd64.AppImage und
# leistung.txt mit allen Messwerten (DIST-006/AK1). Jede Überschreitung bricht ab (AK2).
$ErrorActionPreference = 'Stop'
$root     = Split-Path -Parent $PSScriptRoot
$frontend = Join-Path $root 'frontend'
$dist     = Join-Path $root 'dist'
$report   = Join-Path $dist 'leistung.txt'
$shell    = ($args.Count -eq 1 -and $args[0] -eq 'shell')

if (-not (Test-Path (Join-Path $frontend 'node_modules'))) {
    npm --prefix $frontend ci --no-audit --no-fund 2>&1 | Out-Null
}
$build = npm --prefix $frontend run --silent build 2>&1
if ($LASTEXITCODE -ne 0) { Write-Host 'FEHLER: Build der Oberfläche'; $build | Select-Object -Last 30; exit 1 }

docker build --quiet -t vllm-deck-test:stage1 -f (Join-Path $root 'container/stage1.Dockerfile') (Join-Path $root 'container') | Out-Null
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

# DIST-006: Grenzwerte der Kernlogik, des Dienstes und der Oberfläche
New-Item -ItemType Directory -Force $dist | Out-Null
pwsh (Join-Path $PSScriptRoot 'leistung.ps1') -Bericht $report
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

docker @runArgs vllm-deck-package bash tools/package.sh build
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# Ende-zu-Ende ohne Netz (DIST-005/AK4); Speicher und Startzeit kommen in den Bericht.
$e2e = docker @runArgs --network none vllm-deck-package bash tools/package.sh e2e 2>&1
$code = $LASTEXITCODE
$e2e | ForEach-Object { Write-Host $_ }
if ($code -ne 0) { exit $code }
$e2e | Select-String -Pattern '^MESSUNG (.*)$' | ForEach-Object { "  $($_.Matches[0].Groups[1].Value)" } |
    Add-Content -Path $report -Encoding utf8

# DIST-002/AK2: Start auf frischen Installationen der in der Spec benannten Distributionen
# (Debian/Ubuntu). Die Basis-Images bleiben unverändert; nur Xvfb kommt hinzu.
foreach ($base in 'debian:trixie', 'ubuntu:24.04') {
    docker run --rm --init -v "${root}:/src:ro" -w /src $base bash tools/fresh-start.sh
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
Write-Host "OK: Messwerte in dist/leistung.txt"
exit 0
