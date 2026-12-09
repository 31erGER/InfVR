# Dünner Aufrufer für Windows (START-006/AK4): führt ein Skript aus tools/ im
# Werkzeug-Container aus. Die Logik steht nur in den Shell-Skripten; unter Linux ruft man
# sie direkt auf (tools/test.sh, tools/dev.sh …). Braucht nur Docker.
#
# Aufruf:  pwsh tools/werkzeug.ps1 <skript.sh> [Argumente …]
$ErrorActionPreference = 'Stop'
$root   = Split-Path -Parent $PSScriptRoot
$skript = $args[0]
$rest   = @($args | Select-Object -Skip 1)
if (-not $skript) { Write-Host 'Aufruf: pwsh tools/werkzeug.ps1 <skript.sh> [Argumente …]'; exit 2 }

docker build --quiet -t infvr-tools -f (Join-Path $root 'container/tools.Dockerfile') (Join-Path $root 'container') | Out-Null
if ($LASTEXITCODE -ne 0) { Write-Host 'FEHLER: Werkzeug-Image ließ sich nicht bauen'; exit 1 }

$tty = @()
if (-not [Console]::IsInputRedirected -and -not [Console]::IsOutputRedirected) { $tty = @('-t') }
docker run --rm -i @tty --init `
    -v '/var/run/docker.sock:/var/run/docker.sock' `
    -v "${root}:/work/src" `
    -e INFVR_WERKZEUG=1 `
    infvr-tools bash "tools/$skript" @rest
exit $LASTEXITCODE
