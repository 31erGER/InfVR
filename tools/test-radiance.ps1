# Radiance ohne GPU unter Windows: dünner Aufrufer von tools/test-radiance.sh.
#
# Aufruf:  pwsh tools/test-radiance.ps1 [<Version> | bezug]
& (Join-Path $PSScriptRoot 'werkzeug.ps1') test-radiance.sh @args
exit $LASTEXITCODE
