# Gesamtprüfung unter Windows (DEV-005/AK1, START-006/AK4): dünner Aufrufer von
# tools/test.sh im Werkzeug-Container. Braucht nur Docker und pwsh.
#
# Aufruf:  pwsh tools/test-container.ps1 [kurz | shell | <Befehl ...>]
#   ohne Argumente   Gesamtprüfung
#   kurz             ohne Entwicklungsmodus, Image und Pakete
#   shell            Shell in der Container-Umgebung Stufe 1
#   <Befehl ...>     Befehl in Stufe 1, z. B. cargo test -p infvr-core
& (Join-Path $PSScriptRoot 'werkzeug.ps1') test.sh @args
exit $LASTEXITCODE
