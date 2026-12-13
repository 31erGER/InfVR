#!/usr/bin/env bash
# Paketkette: Leistungsziele messen, .deb und AppImage der Desktop-App bauen und Ende zu
# Ende prüfen, die Dateien der Veröffentlichung zusammenstellen und beide Wege auf frischen
# Distributionen mit den Befehlen der README ausführen (DIST-001, DIST-002, DIST-003,
# DIST-005, DIST-006, DIST-009, DIST-010, PROC-011/AK6, PROC-013, RES-001/AK2, AK3,
# START-002). Braucht nur Docker; Teil der Gesamtprüfung (tools/test.sh).
#
#   tools/pakete.sh          alles
#   tools/pakete.sh shell    Shell in der Umgebung für den Paketbau
#
# Ergebnis in dist/: die Pakete, leistung.txt mit allen Messwerten (DIST-006/AK1) und
# release/ mit den Dateien unter den Namen der Veröffentlichung. Jede Überschreitung eines
# Grenzwerts bricht ab (DIST-006/AK2).
# DIST-020/AK2: Seit Phase 12 bauen und prüfen die Pakete die Oberfläche mit allen Funktionen
# der Phasen 9 bis 11; die Kette läuft in jeder Gesamtprüfung.
set -uo pipefail
. "$(dirname "$0")/lib.sh"
werkzeug "$0" "$@"

PKG_IMAGE=infvr-package
bericht=dist/leistung.txt

# Umgebung für den Paketbau (Ubuntu 24.04); eigenes Build-Verzeichnis, weil andere
# Systembibliotheken als in Stufe 1.
paketbau() {
    docker run --rm --init "$(tty_args)" \
        -v "$SRC:/work/src" -v infvr-target-pkg:/work/target -v infvr-cargo:/cargo-home "$@"
}

baue_stufe1
docker build --quiet -t "$PKG_IMAGE" -f container/package.Dockerfile container >"$log" 2>&1 \
    || fehler "Umgebung für den Paketbau ließ sich nicht bauen" 30
if [ "${1:-}" = shell ]; then
    paketbau "$PKG_IMAGE" bash
    exit $?
fi

# Die Bau-Container arbeiten als gewöhnlicher Benutzer und legen ihre Ergebnisse in dist/
# ab. Den Ordner legt deshalb einer von ihnen an – von der Werkzeug-Umgebung (root)
# angelegt, wäre er für sie nicht beschreibbar.
stufe1 mkdir -p dist >"$log" 2>&1 || fehler "dist/ ließ sich nicht anlegen (Schreibrechte im Quellverzeichnis?)" 5

knoten_pakete
knoten npm run --silent build >"$log" 2>&1 || fehler "Build der Oberfläche" 30

# DIST-006: Grenzwerte der Kernlogik, des Dienstes und der Oberfläche
bash tools/leistung.sh "$bericht" || exit 1
uebergib "$bericht"

paketbau "$PKG_IMAGE" bash tools/package.sh build || exit 1

# Ende zu Ende ohne Netz (DIST-005/AK4); Speicher und Startzeit kommen in den Bericht.
paketbau --network none "$PKG_IMAGE" bash tools/package.sh e2e >"$log" 2>&1
code=$?
cat "$log"
[ "$code" = 0 ] || exit "$code"
grep '^MESSUNG ' "$log" | sed 's/^MESSUNG /  /' >>"$bericht"

# Dateien unter den Namen der Veröffentlichung (DIST-008); daraus installiert die Prüfung.
bash tools/release.sh zusammenstellen || exit 1

# DIST-002/AK2, DIST-009, DIST-010, START-002: beide Wege auf frischen Installationen der
# unterstützten Distributionen. Die Basis-Images bleiben unverändert.
for basis in debian:trixie ubuntu:24.04; do
    docker run --rm --init -v "$SRC:/src:ro" -w /src "$basis" bash tools/fresh-start.sh || exit 1
done
echo "OK: Messwerte in dist/leistung.txt, Dateien der Veröffentlichung in dist/release"
