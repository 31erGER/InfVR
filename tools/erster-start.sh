#!/usr/bin/env bash
# Vom leeren Archiv zum Modellwechsel, bedient nur über die Oberfläche (START-003/AK4).
# Teil der Gesamtprüfung (tools/test.sh) nach tools/server-archiv.sh.
#
# Aufruf:  tools/erster-start.sh [bilder]      (unter Windows: pwsh tools/werkzeug.ps1 erster-start.sh)
#          bilder: jeden Schritt als Bild nach dist/erster-start/ legen
#
# Entpackt das gebaute Archiv des Server-Modus in einem Container ohne Netz, folgt dort in
# WebKitGTK dem Einrichtungsassistenten mit der simulierten Engine, richtet ein zweites Modell
# mit einer zweiten Engine ein und wechselt per Anfrage zwischen beiden (tools/erster-start.py).
# Erfolg: eine Zeile. Fehler: nur die nötige Ausgabe, Exit-Code != 0.
set -uo pipefail
. "$(dirname "$0")/lib.sh"
werkzeug "$0" "$@"

version=$(bash tools/release.sh version)
archiv="dist/infvr-server-${version}-x86_64-linux.tar.gz"
[ -f "$archiv" ] || fehler "Archiv des Server-Modus für Version $version fehlt (tools/server-archiv.sh bauen)"
bilder=()
if [ "${1:-}" = bilder ]; then
    rm -rf dist/erster-start && mkdir -p dist/erster-start && uebergib dist/erster-start
    bilder=(dist/erster-start)
fi

baue_stufe1
stufe1 cargo build --quiet -p mock-engine --bin mock-engine >"$log" 2>&1 || fehler "Build der simulierten Engine" 40
docker build --quiet -t infvr-bildschirm -f container/bildschirm.Dockerfile container >"$log" 2>&1 \
    || fehler "Umgebung der Prüfung ließ sich nicht bauen" 30
docker run --rm --init --network none --user "$BESITZER" \
    -e HOME=/tmp -e XDG_RUNTIME_DIR=/tmp -e NO_AT_BRIDGE=1 -e LANG=de_DE.UTF-8 -e PYTHONDONTWRITEBYTECODE=1 \
    -v "$SRC:/work/src" -v infvr-target:/pruef:ro -w /work/src infvr-bildschirm \
    xvfb-run -a -s '-screen 0 1600x1200x24' \
    python3 tools/erster-start.py "$archiv" /pruef/debug/mock-engine "${bilder[@]}" >"$log" 2>&1 \
    || fehler "Erster Start über die Oberfläche" 80
grep '^OK' "$log"
