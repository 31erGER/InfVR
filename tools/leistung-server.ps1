# Leistungsziele im Server-Modus neben denen der Desktop-App (DIST-020/AK3): dünner Aufrufer
# von tools/leistung-server.sh.
#
# Aufruf:  pwsh tools/leistung-server.ps1 [doku]   (doku: auch docs/leistung.md schreiben)
& (Join-Path $PSScriptRoot 'werkzeug.ps1') leistung-server.sh @args
exit $LASTEXITCODE
