# Paketkette unter Windows (DIST-002): dünner Aufrufer von tools/pakete.sh.
#
# Aufruf:  pwsh tools/package.ps1 [shell]
& (Join-Path $PSScriptRoot 'werkzeug.ps1') pakete.sh @args
exit $LASTEXITCODE
