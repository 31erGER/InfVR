#!/usr/bin/env bash
# Pi-Schleife (DEV-006/AK4, Spec v1.8 §4.1): Ein echter Pi-Client arbeitet über den
# Modell-Endpunkt mit dem festen Modellnamen; die simulierte Engine spielt einen hinterlegten
# Verlauf ab (tools/pi-gespraech.txt): erst ein gestreamter Werkzeugaufruf „write“, dann der
# gestreamte Schlusstext. Bedingung für Phase 11; braucht nur Docker.
#
#   tools/pi-schleife.sh          prüfen; Pi wird beim ersten Lauf installiert
#   tools/pi-schleife.sh neu      Pi vorher neu installieren
#
# Pi kommt mit npm aus dem Netz (Paket @earendil-works/pi-coding-agent, Version aus PI_VERSION,
# Vorgabe die zuletzt bestandene) in das Volume infvr-pi und bleibt dort für spätere Läufe;
# eine andere Version ersetzt sie. Bestanden: 1.10.0 am 13.12.2026. Danach laufen
# Pi und Dienst ohne Netz (PI_OFFLINE). Dienst und Engine kommen aus Stufe 1 (Debug-Bau).
# Erfolg: wenige Zeilen. Fehler: nur die nötige Ausgabe, Exit-Code != 0.
set -uo pipefail
. "$(dirname "$0")/lib.sh"
werkzeug "$0" "$@"

case "${1:-}" in
    "") neu=0 ;;
    neu) neu=1 ;;
    *)
        echo "Aufruf: tools/pi-schleife.sh [neu]"
        exit 2
        ;;
esac

baue_stufe1
stufe1 cargo build --quiet -p infvr-daemon -p mock-engine --bins >"$log" 2>&1 \
    || fehler "Dienst und simulierte Engine ließen sich nicht bauen" 40
docker run --rm --init \
    -v "$SRC:/src:ro" -v infvr-target:/work/target:ro -v infvr-pi:/pi \
    -e PI_VERSION="${PI_VERSION:-1.10.0}" -e PI_NEU="$neu" \
    "$NODE_IMAGE" bash /src/tools/pi-lauf.sh
