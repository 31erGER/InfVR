#!/usr/bin/env bash
# Leistungsziele (DIST-006/AK1, AK2): misst die Grenzwerte der Einzelanforderungen und
# lässt den Lauf scheitern, wenn einer überschritten ist.
#
#   FLAG-003/AK2  Suche über mehr als 100 Flags      < 16 ms je Eingabe   (Oberfläche)
#   ENG-011/AK1   Schema aus dem Zwischenspeicher    < 50 ms              (Stufe 1)
#   TERM-001/AK1  Bündelung der Ausgabe              Takt 50 ms           (Stufe 1)
#   RES-001/AK2   Wachstum durch Ausgabe, Startzeit  im Paketbau          (tools/pakete.sh)
#
# Läuft vor und nach einer Umgestaltung der Oberfläche; UI-005/AK3 verlangt, dass sie mit
# dem neuen Stil wie zuvor besteht. Die Kosten der Unschärfe misst tools/bildschirmfotos.sh.
#
# Aufruf:  tools/leistung.sh [<Berichtsdatei>]
# Erfolg: Tabelle der Messwerte. Fehler: die gescheiterte Messung, Exit-Code 1.
set -uo pipefail
. "$(dirname "$0")/lib.sh"
werkzeug "$0" "$@"

bericht=${1:-}
werte=$(mktemp)
gescheitert=0

# messung <Name> <Befehl…>: sammelt die Zeilen „MESSUNG …“ aus der Ausgabe
messung() {
    local name=$1
    shift
    "$@" >"$log" 2>&1
    local code=$?
    if [ "$code" -ne 0 ] || ! grep -q 'MESSUNG ' "$log"; then
        echo "FEHLER: Messung $name überschreitet ihren Grenzwert oder lief nicht"
        tail -n 25 "$log"
        gescheitert=1
    fi
    grep -o 'MESSUNG .*' "$log" | sed 's/^MESSUNG //' >>"$werte"
}

baue_stufe1
messung 'ENG-011/AK1' stufe1 cargo test -q -p infvr-adapters --test engines eng_011 -- --nocapture
messung 'TERM-001/AK1' stufe1 bash -c \
    'cargo build -q --workspace --bins && cargo test -q -p infvr-daemon --test phase2 term_001 -- --nocapture'
knoten_pakete
messung 'FLAG-003/AK2' knoten npx vitest run src/lib/params.test.ts --project entwicklung \
    -t 'FLAG-003/AK2' --reporter=verbose

if [ -n "$bericht" ]; then
    mkdir -p "$(dirname "$bericht")"
    {
        echo "Leistungsziele (DIST-006), gemessen $(date '+%Y-%m-%d %H:%M')"
        sed 's/^/  /' "$werte"
    } >"$bericht"
fi
[ "$gescheitert" = 0 ] || exit 1
echo 'OK: Leistungsziele eingehalten'
sed 's/^/  /' "$werte"
