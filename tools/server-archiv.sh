#!/usr/bin/env bash
# Server-Modus als eigenständiges Programm (DIST-019): Archiv bauen und auf frischen
# Distributionen prüfen. Teil der Gesamtprüfung (tools/test.sh); braucht nur Docker.
#
#   tools/server-archiv.sh          bauen und auf debian:trixie und ubuntu:24.04 prüfen
#   tools/server-archiv.sh bauen    nur bauen: das Archiv ohne Versionsnummer als echte Datei
#                                   dist/infvr-server-x86_64-linux.tar.gz und dieselbe Datei
#                                   mit Versionsnummer dist/infvr-server-<Version>-x86_64-linux.tar.gz
#                                   (DIST-019/AK10, beide echte Dateien, keine Verknüpfung),
#                                   dazu die Begleit-Notiz dist/infvr-server-<Version>-x86_64-linux.md
#                                   (DIST-019/AK9; die Notiz liegt als RELEASE-<Version>.md auch
#                                   im Archiv). Version automatisch aus Cargo.toml, vorhandene
#                                   versionierte Archive und Notizen in dist/ werden vor dem
#                                   Packen nach dist-backup/ verschoben und dort je Version
#                                   aufbewahrt; das Archiv ohne Versionsnummer wird neu gepackt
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
notiz=dist/infvr-server-${version}-x86_64-linux.md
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

# Vorhandene versionierte Server-Archive und ihre Begleit-Notizen (DIST-019/AK9)
# aus dist/ nach dist-backup/ verschieben, statt sie zu löschen: dist/ enthält
# danach nur den aktuellen Stand, alle früheren Versionen bleiben erhalten.
# Bei gleicher Versionsnummer (z. B. erneuter Bau derselben Version) wird ein
# Zeitstempel angehängt, damit kein vorhandenes Backup überschrieben wird.
# Das Archiv ohne Versionsnummer ($aktuell) ist eine echte Datei und wird beim
# Packen neu geschrieben; hier wird nur eine vorhandene entfernt.
sichern_altarchive() {
    local datei ziel name stempel n muster endung basis
    mkdir -p "$backup" || fehler "dist-backup/ ließ sich nicht anlegen"
    for muster in 'dist/infvr-server-*-x86_64-linux.tar.gz' 'dist/infvr-server-*-x86_64-linux.md'; do
        case "$muster" in *.tar.gz) endung=.tar.gz ;; *) endung=.md ;; esac
        for datei in $muster; do
            [ -f "$datei" ] && [ ! -L "$datei" ] || continue
            name=$(basename "$datei")
            ziel="$backup/$name"
            if [ -e "$ziel" ] || [ -L "$ziel" ]; then
                stempel=$(date +%Y%m%d-%H%M%S)
                basis=${name%$endung}
                ziel="$backup/${basis}.$stempel$endung"
                n=1
                while [ -e "$ziel" ] || [ -L "$ziel" ]; do
                    ziel="$backup/${basis}.$stempel-$n$endung"
                    n=$((n + 1))
                done
            fi
            mv "$datei" "$ziel" || fehler "Altes Archiv $datei ließ sich nicht nach $ziel verschieben"
            [ "$laut" = 1 ] && echo "Altes Archiv nach $ziel verschoben"
        done
    done
    rm -f "$aktuell"
    uebergib "$backup"
}

lizenz() {
    local spdx
    spdx=$(awk -F'"' '/^\[workspace\.package\]/ { drin = 1 } drin && /^license *=/ { print $2; exit }' Cargo.toml)
    printf 'InfVR %s\n\nLizenz: %s (nach Wahl des Empfängers), siehe Cargo.toml des Quellstands.\nQuellen: https://github.com/31erGER/InfVR\n' "$version" "$spdx"
}

# DIST-019/AK9: Freigabenotiz prüfen – Titel mit der Versionsnummer und die
# Pflichtangaben (Version, Bau-Revision, Erstellungszeit, Lizenz, Archiv,
# Inhalt, Änderungen); die Begleitdatei zusätzlich mit Größe und einer
# Prüfsumme, die zum Archiv passt.
pruefe_notiz() {
    local datei=$1 mit_archivdaten=$2 soll
    [ -s "$datei" ] || fehler "DIST-019/AK9: Freigabenotiz $datei fehlt oder ist leer"
    [ "$(head -n 1 "$datei")" = "# InfVR ${version} — Server-Modus für Linux (x86_64)" ] \
        || fehler "DIST-019/AK9: Freigabenotiz $datei nennt die Version nicht im Titel"
    grep -qxF -- "- **Version:** ${version}" "$datei" \
        && grep -qF -- "- **Bau-Revision:** " "$datei" \
        && grep -qF -- "- **Erstellt:** " "$datei" \
        && grep -qF -- "- **Lizenz:** " "$datei" \
        && grep -qxF -- "- **Archiv:** infvr-server-x86_64-linux.tar.gz" "$datei" \
        && grep -q '^## Inhalt$' "$datei" && grep -q '^## Änderungen$' "$datei" \
        || fehler "DIST-019/AK9: Freigabenotiz $datei: Versions- oder Metadaten fehlen"
    if [ "$mit_archivdaten" = 1 ]; then
        soll=$(sha256sum "$aktuell" | awk '{ print $1 }')
        grep -qF -- "- **Archivgröße:** " "$datei" \
            && grep -qxF -- "- **SHA-256 des Archivs:** ${soll}" "$datei" \
            || fehler "DIST-019/AK9: Begleit-Notiz $datei: Größe oder Prüfsumme passt nicht zum Archiv"
    fi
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
    schritt "Schritt 3/3: Archiv packen: Programm, Befehlsprogramm, Lizenz, Freigabenotiz
    und die Ordner konfiguration/, daten/, zwischenspeicher/, protokolle/ (DIST-019/AK8, AK9)"
    local bau_zeit
    bau_zeit=$(date -u +%Y-%m-%dT%H:%M:%SZ)
    lizenz >"$tmp/infvr-server/LIZENZ"
    # DIST-019/AK9: Notiz im Archiv (ohne Archivgröße und -Prüfsumme, die erst
    # nach dem Packen feststehen); die Begleitdatei neben dem Archiv folgt danach.
    bash tools/freigabe-notiz.sh "$version" "$tmp/infvr-server/RELEASE-${version}.md" \
        --revision "$commit" --zeit "$bau_zeit" >"$log" 2>&1 \
        || fehler "DIST-019/AK9: Freigabenotiz für das Archiv ließ sich nicht erzeugen" 20
    pruefe_notiz "$tmp/infvr-server/RELEASE-${version}.md" 0
    # DIST-019/AK8: liegt daten/ neben dem Programm, bleibt alles im Programmordner
    local ordner
    for ordner in konfiguration daten zwischenspeicher protokolle; do
        mkdir -m 700 "$tmp/infvr-server/$ordner"
    done
    chmod 755 "$tmp/infvr-server/infvr-server" "$tmp/infvr-server/infvr-ctl"
    chmod 644 "$tmp/infvr-server/LIZENZ" "$tmp/infvr-server/RELEASE-${version}.md"
    # Vorhandene versionierte Archive nach dist-backup/ verschieben, damit dist/
    # nur den aktuellen Stand enthält; das Archiv ohne Versionsnummer wird neu gepackt.
    sichern_altarchive
    # DIST-019/AK10: Das Bau-Artefakt ist das Archiv ohne Versionsnummer als
    # echte Datei; dieselbe Datei wird zusätzlich mit Versionsnummer in dist/ erzeugt.
    tar -C "$tmp" --owner=0 --group=0 -czf "$aktuell" infvr-server || fehler "Archiv ließ sich nicht packen"
    rm -rf "$tmp"
    cp "$aktuell" "$archiv" || fehler "Archiv mit Versionsnummer $archiv ließ sich nicht erzeugen"
    cmp -s "$aktuell" "$archiv" || fehler "DIST-019/AK10: Archiv ohne und mit Versionsnummer unterscheiden sich"
    # DIST-019/AK9: Begleit-Notiz neben dem Archiv, mit Größe und Prüfsumme des Archivs.
    bash tools/freigabe-notiz.sh "$version" "$notiz" --archiv "$aktuell" \
        --revision "$commit" --zeit "$bau_zeit" >"$log" 2>&1 \
        || fehler "DIST-019/AK9: Begleit-Notiz $notiz ließ sich nicht erzeugen" 20
    pruefe_notiz "$notiz" 1
    cp "$aktuell" "$download/infvr-server-x86_64-linux.tar.gz"
    uebergib "$aktuell" "$archiv" "$download" "$notiz"
    # DIST-019/AK1, AK8, AK9: Programm, Befehlsprogramm, Lizenz, Freigabenotiz
    # und die vier leeren Ordner – nichts sonst.
    [ "$(tar -tzf "$aktuell" | sort | paste -sd' ' -)" = "infvr-server/ infvr-server/LIZENZ infvr-server/RELEASE-${version}.md infvr-server/daten/ infvr-server/infvr-ctl infvr-server/infvr-server infvr-server/konfiguration/ infvr-server/protokolle/ infvr-server/zwischenspeicher/" ] \
        || fehler "DIST-019/AK1: Inhalt des Archivs: $(tar -tzf "$aktuell" | paste -sd' ' -)"
    echo "OK: Archiv $aktuell${commit:+ ($commit)} ($(( $(stat -c %s "$aktuell") / 1000000 )) MB), Kopie $archiv und Notiz $notiz: infvr-server, infvr-ctl, LIZENZ, RELEASE-${version}.md, Ordner für Konfiguration, Daten, Zwischenspeicher, Protokolle"
    if [ "$laut" = 1 ]; then
        echo "Weiter: mkdir -p ~/Programme && tar -xzf $aktuell -C ~/Programme && ~/Programme/infvr-server/infvr-server"
        echo "        (oder mit Versionsnummer über $archiv)"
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
