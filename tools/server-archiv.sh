#!/usr/bin/env bash
# Server-Modus als eigenständiges Programm (DIST-019): Archiv bauen und auf frischen
# Distributionen prüfen. Teil der Gesamtprüfung (tools/test.sh); braucht nur Docker.
#
#   tools/server-archiv.sh          bauen und auf debian:trixie und ubuntu:24.04 prüfen
#   tools/server-archiv.sh bauen    nur bauen: dist/infvr-server-<Version>-x86_64-linux.tar.gz
#
# Gebaut wird mit demselben Schritt wie das Container-Image (Stufe „build“ in
# container/Dockerfile, Spec v1.8 §3). Die Prüfung im frischen Container (tools/server-frisch.sh)
# führt den Schnellstart „Eigenständiges Programm“ wörtlich aus der README aus; die
# Download-Adresse zeigt dabei auf die lokale Datei (START-002/AK3).
# Erfolg: eine Zeile je Schritt. Fehler: nur die nötige Ausgabe, Exit-Code != 0.
set -uo pipefail
. "$(dirname "$0")/lib.sh"
werkzeug "$0" "$@"

version=$(bash tools/release.sh version)
archiv=dist/infvr-server-${version}-x86_64-linux.tar.gz
# gleichbleibender Name der Veröffentlichung (DIST-008/AK1), für die Prüfung des Schnellstarts
download=dist/server-pruefung
bau_image=infvr-archiv:bau

lizenz() {
    local spdx
    spdx=$(awk -F'"' '/^\[workspace\.package\]/ { drin = 1 } drin && /^license *=/ { print $2; exit }' Cargo.toml)
    printf 'InfVR %s\n\nLizenz: %s (nach Wahl des Empfängers), siehe Cargo.toml des Quellstands.\nQuellen: https://github.com/31erGER/InfVR\n' "$version" "$spdx"
}

bauen() {
    DOCKER_BUILDKIT=1 docker build --target build -t "$bau_image" -f container/Dockerfile . >"$log" 2>&1 \
        || fehler "DIST-019/AK1: Programme für das Archiv ließen sich nicht bauen" 40
    local tmp=dist/server-archiv id
    rm -rf "$tmp" "$download"
    mkdir -p "$tmp/infvr-server" "$download"
    id=$(docker create "$bau_image" 2>"$log") || fehler "Bau-Image ließ sich nicht öffnen"
    docker cp "$id:/out/infvr-server" "$tmp/infvr-server/" >"$log" 2>&1 \
        && docker cp "$id:/out/infvr-ctl" "$tmp/infvr-server/" >>"$log" 2>&1
    local kopiert=$?
    docker rm "$id" >/dev/null 2>&1
    [ "$kopiert" = 0 ] || fehler "Programme ließen sich nicht aus dem Bau-Image holen"
    lizenz >"$tmp/infvr-server/LIZENZ"
    chmod 755 "$tmp/infvr-server/infvr-server" "$tmp/infvr-server/infvr-ctl"
    chmod 644 "$tmp/infvr-server/LIZENZ"
    tar -C "$tmp" --owner=0 --group=0 -czf "$archiv" infvr-server || fehler "Archiv ließ sich nicht packen"
    rm -rf "$tmp"
    cp "$archiv" "$download/infvr-server-x86_64-linux.tar.gz"
    uebergib "$archiv" "$download"
    # DIST-019/AK1: genau Programm, Befehlsprogramm und Lizenz
    [ "$(tar -tzf "$archiv" | sort | paste -sd' ' -)" = "infvr-server/ infvr-server/LIZENZ infvr-server/infvr-ctl infvr-server/infvr-server" ] \
        || fehler "DIST-019/AK1: Inhalt des Archivs: $(tar -tzf "$archiv" | paste -sd' ' -)"
    echo "OK: Archiv $archiv ($(( $(stat -c %s "$archiv") / 1000000 )) MB): infvr-server, infvr-ctl, LIZENZ"
}

pruefen() {
    local basis
    for basis in debian:trixie ubuntu:24.04; do
        docker run --rm --init -v "$SRC:/src:ro" -w /src "$basis" bash tools/server-frisch.sh >"$log" 2>&1 \
            || fehler "DIST-019: Prüfung auf $basis gescheitert" 40
        tail -n 1 "$log"
    done
}

case "${1:-}" in
    bauen) bauen ;;
    "")
        bauen
        pruefen
        ;;
    *)
        echo "Aufruf: tools/server-archiv.sh [bauen]"
        exit 2
        ;;
esac
