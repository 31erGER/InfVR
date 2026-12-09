# Früherer Name des Entwicklungsmodus; ruft tools/dev.ps1 (und damit tools/dev.sh über
# tools/werkzeug.ps1) mit denselben Argumenten auf.
& (Join-Path $PSScriptRoot 'dev.ps1') @args
exit $LASTEXITCODE
