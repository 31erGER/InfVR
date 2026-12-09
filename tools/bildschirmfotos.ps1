# Bildschirmfotos aller Ansichten und Dialoge in beiden Farbschemata (UI-003 AK5): dünner
# Aufrufer von tools/bildschirmfotos.sh.
#
# Aufruf:  pwsh tools/bildschirmfotos.ps1 [<Zielordner im Projekt>]   (Vorgabe dist/bildschirmfotos)
& (Join-Path $PSScriptRoot 'werkzeug.ps1') bildschirmfotos.sh @args
exit $LASTEXITCODE
