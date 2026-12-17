#!/usr/bin/env bash
# Gesamtprüfung (DEV-005/AK1, START-006/AK2). Auf dem Rechner ist nur Docker nötig.
#
#   tools/test.sh                Gesamtprüfung: Stufe 1 (Formatierung, Clippy, Build, alle
#                                Tests), Oberfläche, Dokumentation, Entwicklungsmodus,
#                                Container-Image, Archiv des Server-Modus, Pakete mit
#                                Schnellstart, erster Start über die Oberfläche,
#                                AK-Abdeckung
#   tools/test.sh kurz           ohne Entwicklungsmodus, Image und Pakete – für zwischendurch
#   tools/test.sh oberflaeche    nur Typprüfung und Tests der Oberfläche
#   tools/test.sh shell          Shell in der Container-Umgebung Stufe 1
#   tools/test.sh <Befehl …>     Befehl in Stufe 1, z. B. tools/test.sh cargo test -p infvr-core
#
# Unter Windows: pwsh tools/test-container.ps1 mit denselben Argumenten.
# Erfolg: je Abschnitt eine Zeile. Fehler: nur die nötige Ausgabe, Exit-Code != 0.
set -uo pipefail
. "$(dirname "$0")/lib.sh"
werkzeug "$0" "$@"

# Phase, bis zu der jedes Akzeptanzkriterium einen Test haben muss (DEV-003/AK1)
PHASE=13

# Oberfläche: Typprüfung und Tests
oberflaeche() {
    # UI-001/AK6: Farbwerte nur in der Farbdefinition
    bash tools/check-farben.sh || exit 1
    knoten_pakete
    knoten npm run --silent check >"$log" 2>&1 || fehler "Typprüfung der Oberfläche" 30
    knoten npm run --silent test >"$log" 2>&1 || fehler "Tests der Oberfläche" 60
    # Die Zusammenfassung von vitest ist eingefärbt; gezählt wird ohne Farbcodes.
    echo "OK: Oberfläche: Typprüfung, $(sed 's/\x1b\[[0-9;]*m//g' "$log" | grep -E '^ *Tests ' | grep -oE '[0-9]+ passed' | grep -oE '[0-9]+' | head -n1) Tests bestanden"
    # UI-005/AK1: die gebaute Oberfläche lädt nichts aus dem Netz, Schriften mit Lizenztext
    knoten npm run --silent build >"$log" 2>&1 || fehler "Bau der Oberfläche" 30
    bash tools/check-netz.sh || exit 1
}

if [ "${1:-}" = oberflaeche ]; then
    oberflaeche
    exit 0
fi

baue_stufe1
case "${1:-}" in
    "" | kurz) ;;
    shell)
        stufe1 bash
        exit $?
        ;;
    *)
        [ "$1" = -- ] && shift
        stufe1 "$@"
        exit $?
        ;;
esac

# START-006/AK3: Die Prüfung selbst läuft in einer Umgebung ohne PowerShell, Rust und Node.
for programm in pwsh cargo rustc node npm; do
    if command -v "$programm" >/dev/null 2>&1; then
        fehler "START-006/AK3: $programm ist in der Werkzeug-Umgebung vorhanden – die Prüfung beweist nichts"
    fi
done

stufe1 bash tools/ci.sh || exit 1
# DEV-006/AK2: Dienst zuerst – bis zur Freigabe keine Ansichten
stufe1 bash tools/check-freigabe.sh || exit 1

oberflaeche

bash tools/doku.sh || exit 1

if [ "${1:-}" != kurz ]; then
    bash tools/dev.sh pruefen || exit 1
    bash tools/image.sh || exit 1
    bash tools/server-archiv.sh || exit 1
    bash tools/pakete.sh || exit 1
    # START-003/AK4: vom leeren Archiv über den Assistenten zum Modellwechsel per Anfrage
    bash tools/erster-start.sh || exit 1
    # DIST-020/AK3: dieselben Leistungsziele im Server-Modus, neben denen der Desktop-App
    bash tools/leistung-server.sh || exit 1
    bash tools/schnellstart.sh container || exit 1
    # DIST-008/AK4: Eine Versionsmarke, die nicht zum Quellstand passt, bricht den Ablauf ab.
    if bash tools/release.sh v0.0.0-unpassend >"$log" 2>&1 || ! grep -q 'DIST-008/AK4' "$log"; then
        fehler "DIST-008/AK4: unpassende Versionsmarke wird nicht abgewiesen" 10
    fi
fi

# DEV-003/AK1: jedes Akzeptanzkriterium der umgesetzten Phasen hat einen Test.
bash tools/check-ak.sh "$PHASE"
