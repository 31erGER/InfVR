#!/usr/bin/env bash
# Server-Modus als eigenständiges Programm (DIST-019): Archiv bauen und auf frischen
# Distributionen prüfen. Teil der Gesamtprüfung (tools/test.sh); braucht nur Docker.
#
#   tools/server-archiv.sh          bauen und auf debian:trixie und ubuntu:24.04 prüfen
#   tools/server-archiv.sh bauen    nur bauen: dist/infvr-server-<Version>-x86_64-linux.tar.gz
#                                   (Version automatisch aus Cargo.toml, vorhandene Archive in
#                                   dist/ werden vor dem Packen nach dist-backup/ verschoben und
#                                   dort je Version aufbewahrt; dist/infvr-server-x86_64-linux.tar.gz
#                                   zeigt stets auf den neuesten Stand)
#
# Gebaut wird mit demselben Schritt wie das Container-Image (Stufe „build“ in
# container/Dockerfile, Spec v1.8 §3). Die Prüfung im frischen Container (tools/server-frisch.sh)
# führt den Schnellstart „Eigenständiges Programm“ wörtlich aus der README aus; die
# Download-Adresse zeigt dabei auf die lokale Datei (START-002/AK3).
# In der Gesamtprüfung: eine Zeile je Schritt, bei Fehlern nur die nötige Ausgabe, Exit-Code != 0.
# Mit `bauen` von Hand: Schritte mit Erklärung und die Ausgabe des Baus laufend im Terminal.
set -uo pipefail
. "$(dirname "$0")/lib.sh"
werkzeug "$0" "$@"

# Version automatisch aus dem Projektstand lesen und Einheitlichkeit prüfen (DIST-022/AK1)
bash tools/version.sh check >"$log" 2>&1 || fehler "DIST-022/AK1: Projektversionen weichen voneinander ab (tools/version.sh check)" 20
version=$(bash tools/release.sh version)
archiv=dist/infvr-server-${version}-x86_64-linux.tar.gz
aktuell=dist/infvr-server-x86_64-linux.tar.gz
backup=dist-backup
# gleichbleibender Name der Veröffentlichung (DIST-008/AK1), für die Prüfung des Schnellstarts
download=dist/server-pruefung
bau_image=infvr-archiv:bau
# laut: von Hand gestartet (`bauen`), dann Schritte und Ausgabe zeigen
laut=0
[ "${1:-}" = bauen ] && laut=1

schritt() {
    [ "$laut" = 1 ] && printf '\n==> %s\n' "$1"
    return 0
}

# Vorhandene Server-Archive aus dist/ nach dist-backup/ verschieben, statt sie zu
# löschen: dist/ enthält danach nur den aktuellen Stand, alle früheren Versionen
# bleiben erhalten. Bei gleicher Versionsnummer (z. B. erneuter Bau derselben
# Version) wird ein Zeitstempel angehängt, damit kein vorhandenes Backup
# überschrieben wird. Der Verweis $aktuell ist nur ein Link und wird neu angelegt.
sichern_altarchive() {
    local datei ziel name stempel n
    mkdir -p "$backup" || fehler "dist-backup/ ließ sich nicht anlegen"
    for datei in dist/infvr-server-*-x86_64-linux.tar.gz; do
        [ -f "$datei" ] && [ ! -L "$datei" ] || continue
        name=$(basename "$datei")
        ziel="$backup/$name"
        if [ -e "$ziel" ] || [ -L "$ziel" ]; then
            stempel=$(date +%Y%m%d-%H%M%S)
            ziel="$backup/${name%.tar.gz}.$stempel.tar.gz"
            n=1
            while [ -e "$ziel" ] || [ -L "$ziel" ]; do
                ziel="$backup/${name%.tar.gz}.$stempel-$n.tar.gz"
                n=$((n + 1))
            done
        fi
        mv "$datei" "$ziel" || fehler "Altes Archiv $datei ließ sich nicht nach $ziel verschieben"
        [ "$laut" = 1 ] && echo "Altes Archiv nach $ziel verschoben"
    done
    rm -f "$aktuell"
    uebergib "$backup"
}

lizenz() {
    local spdx
    spdx=$(awk -F'"' '/^\[workspace\.package\]/ { drin = 1 } drin && /^license *=/ { print $2; exit }' Cargo.toml)
    printf 'InfVR %s\n\nLizenz: %s (nach Wahl des Empfängers), siehe Cargo.toml des Quellstands.\nQuellen: https://github.com/31erGER/InfVR\n' "$version" "$spdx"
}

bauen() {
    local commit
    commit=$(bau_commit)
    schritt "Schritt 1/3: infvr-server $version${commit:+ ($commit)} übersetzen (Stufe „build“ in container/Dockerfile)
    a) Oberfläche: npm ci und npm run build im Node-Container (frontend/ → dist/)
    b) Rust: cargo build --release für infvr-server (Dienst, Modell-Endpunkt und Oberfläche
       in einem Programm) und infvr-ctl (Befehlsprogramm); die Oberfläche wird eingebettet
    Der erste Bau lädt die Basis-Images und Pakete und dauert einige Minuten; spätere Bauten
    nutzen den Zwischenspeicher von Docker."
    if [ "$laut" = 1 ]; then
        # ohne Git in der Werkzeug-Umgebung: keine Warnung über fehlende Angaben zum Commit
        BUILDX_GIT_INFO=false DOCKER_BUILDKIT=1 docker build --progress=plain --target build \
            --build-arg "INFVR_BUILD_COMMIT=$commit" -t "$bau_image" \
            -f container/Dockerfile . 2>&1 | tee "$log"
        [ "${PIPESTATUS[0]}" = 0 ] || fehler "DIST-019/AK1: Programme für das Archiv ließen sich nicht bauen" 0
    else
        DOCKER_BUILDKIT=1 docker build --target build \
            --build-arg "INFVR_BUILD_COMMIT=$commit" -t "$bau_image" -f container/Dockerfile . >"$log" 2>&1 \
            || fehler "DIST-019/AK1: Programme für das Archiv ließen sich nicht bauen" 40
    fi
    schritt "Schritt 2/3: infvr-server und infvr-ctl aus dem Bau-Image holen"
    local tmp=dist/server-archiv id
    rm -rf "$tmp" "$download"
    mkdir -p "$tmp/infvr-server" "$download"
    id=$(docker create "$bau_image" 2>"$log") || fehler "Bau-Image ließ sich nicht öffnen"
    docker cp "$id:/out/infvr-server" "$tmp/infvr-server/" >"$log" 2>&1 \
        && docker cp "$id:/out/infvr-ctl" "$tmp/infvr-server/" >>"$log" 2>&1
    local kopiert=$?
    docker rm "$id" >/dev/null 2>&1
    [ "$kopiert" = 0 ] || fehler "Programme ließen sich nicht aus dem Bau-Image holen"
    schritt "Schritt 3/3: Archiv packen: Programm, Befehlsprogramm, Lizenz und die Ordner
    konfiguration/, daten/, zwischenspeicher/, protokolle/ (DIST-019/AK8)"
    lizenz >"$tmp/infvr-server/LIZENZ"
    # DIST-019/AK8: liegt daten/ neben dem Programm, bleibt alles im Programmordner
    local ordner
    for ordner in konfiguration daten zwischenspeicher protokolle; do
        mkdir -m 700 "$tmp/infvr-server/$ordner"
    done
    chmod 755 "$tmp/infvr-server/infvr-server" "$tmp/infvr-server/infvr-ctl"
    chmod 644 "$tmp/infvr-server/LIZENZ"
    # Vorhandene Server-Archive nach dist-backup/ verschieben, damit Platzhalter
    # (dist/infvr-server-*-x86_64-linux.tar.gz) stets eindeutig den aktuellen Stand treffen.
    sichern_altarchive
    tar -C "$tmp" --owner=0 --group=0 -czf "$archiv" infvr-server || fehler "Archiv ließ sich nicht packen"
    rm -rf "$tmp"
    ln -sf "$(basename "$archiv")" "$aktuell"
    cp "$archiv" "$download/infvr-server-x86_64-linux.tar.gz"
    uebergib "$archiv" "$aktuell" "$download"
    # DIST-019/AK1, AK8: genau Programm, Befehlsprogramm, Lizenz und die vier leeren Ordner
    [ "$(tar -tzf "$archiv" | sort | paste -sd' ' -)" = "infvr-server/ infvr-server/LIZENZ infvr-server/daten/ infvr-server/infvr-ctl infvr-server/infvr-server infvr-server/konfiguration/ infvr-server/protokolle/ infvr-server/zwischenspeicher/" ] \
        || fehler "DIST-019/AK1: Inhalt des Archivs: $(tar -tzf "$archiv" | paste -sd' ' -)"
    echo "OK: Archiv $archiv${commit:+ ($commit)} ($(( $(stat -c %s "$archiv") / 1000000 )) MB): infvr-server, infvr-ctl, LIZENZ, Ordner für Konfiguration, Daten, Zwischenspeicher, Protokolle"
    if [ "$laut" = 1 ]; then
        echo "Weiter: mkdir -p ~/Programme && tar -xzf $archiv -C ~/Programme && ~/Programme/infvr-server/infvr-server"
        echo "        (oder stets aktuell über den Verweis $aktuell)"
    fi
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
