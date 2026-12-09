# Leistungsziele unter Windows (DIST-006): dünner Aufrufer von tools/leistung.sh.
#
# Aufruf:  pwsh tools/leistung.ps1 [-Bericht <Datei im Projekt, z. B. dist/leistung.txt>]
param([string]$Bericht = '')
& (Join-Path $PSScriptRoot 'werkzeug.ps1') leistung.sh $Bericht
exit $LASTEXITCODE
