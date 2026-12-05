# Container-Umgebung Stufe 2: Tests gegen ein echtes vLLM ohne GPU (DEV-005/AK2, AK3, AK4).
#
# Aufruf:  pwsh tools/test-vllm.ps1 [latest | bezug]
#   ohne Angabe die festgeschriebene Version aus container/stage2.Dockerfile;
#   "latest" zeigt früh, ob ein Update die Schema-Ermittlung bricht;
#   "bezug" bezieht vLLM nach der mitgelieferten Vorlage (Variante CPU) wie die App
#   (ENG-014) – lädt aus dem Netz und dauert einige Minuten; der Download-Cache von uv
#   liegt in einem Volume und beschleunigt Wiederholungen.
$ErrorActionPreference = 'Stop'
$root    = Split-Path -Parent $PSScriptRoot
$bezug   = ($args.Count -gt 0 -and $args[0] -eq 'bezug')
$version = if ($args.Count -gt 0 -and -not $bezug) { $args[0] } else { '' }
$image   = if ($version) { "vllm-deck-test:stage2-$version" } else { 'vllm-deck-test:stage2' }

docker build --quiet -t vllm-deck-test:stage1 -f (Join-Path $root 'container/stage1.Dockerfile') (Join-Path $root 'container') | Out-Null
$buildArgs = @('build', '--quiet', '-t', $image, '-f', (Join-Path $root 'container/stage2.Dockerfile'))
if ($version) { $buildArgs += @('--build-arg', "VLLM_VERSION=$version") }
docker @buildArgs (Join-Path $root 'container') | Out-Null
if ($LASTEXITCODE -ne 0) { Write-Host 'FEHLER: Image für Stufe 2 ließ sich nicht bauen'; exit 1 }

if ($bezug) {
    $log = docker run --rm --init -v "${root}:/work/src" -v 'vllm-deck-target:/work/target' -v 'vllm-deck-cargo:/cargo-home' `
        -v 'vllm-deck-uvcache:/home/deck/.cache/uv' `
        $image cargo test -p deck-daemon --test install_real -- --ignored --nocapture 2>&1
    if ($LASTEXITCODE -ne 0) { Write-Host 'FEHLER: Bezug von vLLM'; $log | Select-Object -Last 60; exit 1 }
    $log | Select-String -Pattern 'PAKET' | ForEach-Object { $_.Line -replace '^.*PAKET ', '' }
    Write-Host 'OK: Bezug von vLLM nach Vorlage (CPU), Schema ermittelt, vollständig entfernt'
    exit 0
}

$installed = docker run --rm $image /opt/vllm/bin/python -c "import importlib.metadata as m; print(m.version('vllm'))"
$log = docker run --rm --init -v "${root}:/work/src" -v 'vllm-deck-target:/work/target' -v 'vllm-deck-cargo:/cargo-home' `
    $image cargo test -p deck-adapters --test vllm_real -- --ignored --test-threads 2 2>&1
if ($LASTEXITCODE -ne 0) {
    Write-Host "FEHLER: Tests gegen vLLM $installed"
    $log | Select-Object -Last 60
    exit 1
}
$passed = ($log | Select-String -Pattern '(\d+) passed' | ForEach-Object { [int]$_.Matches[0].Groups[1].Value } | Measure-Object -Sum).Sum
Write-Host "OK: Stufe 2 mit vLLM ${installed}: $passed Tests bestanden"
