#!/usr/bin/env bash
# Leistungsziele im Server-Modus neben denen der Desktop-App (DIST-020/AK3, DIST-006).
#
# Aufruf:  tools/leistung-server.sh [doku]   (unter Windows: pwsh tools/leistung-server.ps1 [doku])
#
# Misst am gebauten Archiv des Server-Modus (tools/server-archiv.sh bauen) mit WebKitGTK als
# Browser, in einem Container ohne Netz: Kaltstart bis zur bedienbaren Oberfläche, Speicher
# von Server und Oberfläche, Wachstum durch die Ausgabe der simulierten Engine (aus
# dist/pruefung, tools/package.ps1). Schreibt dist/leistung-server.txt und erzeugt daraus und
# aus dist/leistung.txt (Desktop-App, tools/package.ps1) dist/leistung-vergleich.md mit beiden
# nebeneinander; mit „doku“ auch docs/leistung.md (eingecheckt, DIST-020/AK3). Teil der
# Gesamtprüfung nach dem Paketbau; jede Überschreitung eines Grenzwerts bricht ab (DIST-006/AK2).
# Erfolg: die Messwerte. Fehler: nur die nötige Ausgabe, Exit-Code != 0.
set -uo pipefail
. "$(dirname "$0")/lib.sh"
werkzeug "$0" "$@"

version=$(bash tools/release.sh version)
archiv="dist/infvr-server-${version}-x86_64-linux.tar.gz"
[ -f "$archiv" ] || fehler "Archiv des Server-Modus für Version $version fehlt (tools/server-archiv.sh bauen)"
mock=dist/pruefung/mock-engine
[ -x "$mock" ] || fehler "simulierte Engine fehlt in dist/pruefung (pwsh tools/package.ps1)"
[ -s dist/leistung.txt ] || fehler "Messwerte der Desktop-App fehlen in dist/leistung.txt (pwsh tools/package.ps1)"

docker build --quiet -t infvr-bildschirm -f container/bildschirm.Dockerfile container >"$log" 2>&1 \
    || fehler "Umgebung der Messung ließ sich nicht bauen" 30
# Zweimal: WebKitGTK eingestellt wie die Web-Ansicht der Hülle, und mit seinen Vorgaben wie ein
# gewöhnlicher Browser – so zeigt der Vergleich, was an der Oberfläche und was am Browser liegt.
messe() {
    local bericht=$1
    shift
    docker run --rm --init --network none --user "$BESITZER" \
        -e HOME=/tmp -e NO_AT_BRIDGE=1 -e LANG=de_DE.UTF-8 "$@" \
        -v "$SRC:/work/src" -w /work/src infvr-bildschirm \
        xvfb-run -a -s '-screen 0 1600x1200x24' \
        python3 tools/leistung-server.py "$archiv" "$mock" "$bericht" >"$log" 2>&1 \
        || fehler "Messung im Server-Modus ($bericht)" 40
    uebergib "$bericht"
}
messe dist/leistung-server-huelle.txt -e INFVR_WIE_HUELLE=1 -e WEBKIT_DISABLE_DMABUF_RENDERER=1
messe dist/leistung-server.txt

# Vergleich: je Größe der Wert beider Wege
wert() { grep -m1 "$2" "$1" | sed -E "s/^(MESSUNG )?[[:space:]]*//"; }
{
    echo "# Leistung: Server-Modus und Desktop-App"
    echo
    echo "Erzeugt von \`tools/leistung-server.sh\` am $(date '+%d.%m.%Y %H:%M') (DIST-020/AK3, DIST-006). Beide Messungen"
    echo "unter Xvfb ohne GPU auf demselben Rechner; die Desktop-App aus \`tools/package.ps1\` (\`dist/leistung.txt\`),"
    echo "der Server-Modus aus dem Archiv \`$(basename "$archiv")\` mit WebKitGTK als Browser, einmal eingestellt wie die"
    echo "Web-Ansicht der Hülle (ohne Hardwarebeschleunigung, ohne DMA-BUF-Renderer, Cache für Dokumente), einmal mit den"
    echo "Vorgaben von WebKitGTK wie ein gewöhnlicher Browser. Im Server-Modus läuft der Browser schon; gemessen wird ab"
    echo "dem Start von \`infvr-server\`."
    echo
    echo "| Größe | Desktop-App | Server-Modus, Browser wie die Hülle | Server-Modus, Browser mit Vorgaben |"
    echo "|---|---|---|---|"
    for muster in 'DIST-006/AK3' 'Speicher:' 'RES-001/AK2'; do
        d=$(wert dist/leistung.txt "$muster")
        h=$(wert dist/leistung-server-huelle.txt "$muster")
        s=$(wert dist/leistung-server.txt "$muster")
        titel=$(sed -E 's/:.*//' <<<"${s:-$d}")
        printf '| %s | %s | %s | %s |\n' "$titel" "${d#*: }" "${h#*: }" "${s#*: }"
    done
    echo
    echo "**Einordnung.** Dienst und Server brauchen in beiden Wegen wenige MB; den Speicher bestimmt die Web-Ansicht, und"
    echo "deren Bedarf hängt an den Einstellungen des Browsers: Eingestellt wie die Hülle braucht der Web-Prozess im"
    echo "Server-Modus etwa so viel wie in der Desktop-App, mit den Vorgaben von WebKitGTK ein Mehrfaches. Die Desktop-App"
    echo "zählt dazu ihr eigenes Programm (\`infvr\`, GTK und Tauri), dem im Server-Modus das Programm des Browsers"
    echo "entspricht, das hier nicht mitgezählt ist. Was eine native Anwendung über die Hülle hinaus bringen müsste, entscheidet"
    echo "sich damit an der Web-Ansicht, nicht am Dienst (DIST-020, Details)."
    echo
    echo "Die Werte der Kernlogik (Suche, Schema aus dem Zwischenspeicher, Bündelung der Ausgabe) hängen nicht vom Weg ab;"
    echo "sie stehen in \`dist/leistung.txt\` (\`tools/leistung.ps1\`)."
} >dist/leistung-vergleich.md
uebergib dist/leistung-vergleich.md
sed 's/^MESSUNG /OK: Server-Modus, Browser wie die Hülle: /' dist/leistung-server-huelle.txt
sed 's/^MESSUNG /OK: Server-Modus, Browser mit Vorgaben: /' dist/leistung-server.txt
if [ "${1:-}" = doku ]; then
    cp dist/leistung-vergleich.md docs/leistung.md && uebergib docs/leistung.md
    echo "OK: docs/leistung.md mit Desktop-App und Server-Modus nebeneinander (DIST-020/AK3)"
else
    echo "OK: dist/leistung-vergleich.md mit Desktop-App und Server-Modus nebeneinander (DIST-020/AK3)"
fi
