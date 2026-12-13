#!/usr/bin/env bash
# Veröffentlichung einer Version (DIST-008) – lokal immer als Trockenlauf.
#
#   tools/release.sh <Versionsmarke>   Trockenlauf (DIST-008/AK5): prüft die Versionsmarke
#                                      (z. B. v0.1.0), führt die Gesamtprüfung aus, baut und
#                                      benennt alle Ergebnisse und prüft Namen und
#                                      Prüfsummen. Lädt nichts hoch.
#   tools/release.sh zusammenstellen   legt die Dateien aus dist/ unter den Namen der
#                                      Veröffentlichung nach dist/release und prüft sie
#                                      (Teil der Gesamtprüfung)
#   tools/release.sh pruefen           prüft Namen und Prüfsummen in dist/release
#   tools/release.sh version           nennt die Version des Quellstands
#
# Hochgeladen wird ausschließlich vom Ablauf .github/workflows/release.yml, und erst nach
# diesem Trockenlauf. Dafür braucht es Einstellungen des Auftraggebers auf GitHub.
# Erfolg: knappe Zusammenfassung. Fehler: nur die nötige Ausgabe, Exit-Code != 0.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1

ADRESSE='https://github.com/31erGER/InfVR/releases/latest/download'
REGISTRY_IMAGE=ghcr.io/31erger/infvr
ziel=dist/release

# Die Version kommt aus Cargo.toml (Spec v1.4 §2).
version() { awk -F'"' '/^\[workspace\.package\]/ { drin = 1 } drin && /^version *=/ { print $2; exit }' Cargo.toml; }

# DIST-008/AK1: gleichbleibende Namen und dieselben Pakete mit Versionsnummer
namen() {
    printf '%s\n' infvr_amd64.deb "infvr_$1_amd64.deb" InfVR-x86_64.AppImage "InfVR-$1-x86_64.AppImage" compose.yaml \
        infvr-server-x86_64-linux.tar.gz "infvr-server-$1-x86_64-linux.tar.gz"
}

scheitere() { echo "FEHLER: $1"; exit 1; }

pruefen() {
    local v=$1 name
    [ -d "$ziel" ] || scheitere "$ziel fehlt (tools/release.sh zusammenstellen)"
    # DIST-008/AK1: genau diese Dateien, nichts sonst
    local soll ist
    soll=$( { namen "$v"; echo SHA256SUMS; } | sort)
    ist=$(cd "$ziel" && find . -maxdepth 1 -type f | sed 's|^\./||' | sort)
    [ "$soll" = "$ist" ] || scheitere "DIST-008/AK1: Dateien der Veröffentlichung stimmen nicht. Erwartet: $(echo $soll) – vorhanden: $(echo $ist)"
    cmp -s "$ziel/infvr_amd64.deb" "$ziel/infvr_${v}_amd64.deb" || scheitere "DIST-008/AK1: .deb mit und ohne Versionsnummer unterscheiden sich"
    cmp -s "$ziel/InfVR-x86_64.AppImage" "$ziel/InfVR-${v}-x86_64.AppImage" || scheitere "DIST-008/AK1: AppImage mit und ohne Versionsnummer unterscheiden sich"
    cmp -s "$ziel/compose.yaml" compose.yaml || scheitere "DIST-008/AK1: compose.yaml entspricht nicht dem Quellstand"
    cmp -s "$ziel/infvr-server-x86_64-linux.tar.gz" "$ziel/infvr-server-${v}-x86_64-linux.tar.gz" \
        || scheitere "DIST-008/AK1: Archiv des Server-Modus mit und ohne Versionsnummer unterscheiden sich"
    # DIST-019/AK1: Programm des Server-Modus und Befehlsprogramm
    # Inhalt erst lesen: `tar … | grep -q` scheitert unter pipefail, sobald grep früh endet.
    local inhalt
    inhalt=$(tar -tzf "$ziel/infvr-server-x86_64-linux.tar.gz") || scheitere "DIST-019/AK1: Archiv nicht lesbar"
    grep -qx 'infvr-server/infvr-server' <<<"$inhalt" && grep -qx 'infvr-server/infvr-ctl' <<<"$inhalt" \
        || scheitere "DIST-019/AK1: Das Archiv enthält infvr-server und infvr-ctl nicht"
    grep -q "$REGISTRY_IMAGE" "$ziel/compose.yaml" || scheitere "compose.yaml nennt das veröffentlichte Image nicht"
    # Inhalt passt zum Namen und zur Version des Quellstands
    [ "$(dpkg-deb -f "$ziel/infvr_amd64.deb" Package Version Architecture | awk '{print $2}' | paste -sd' ' -)" = "infvr $v amd64" ] \
        || scheitere "DIST-008/AK1: das .deb ist nicht infvr $v für amd64"
    [ "$(head -c 4 "$ziel/InfVR-x86_64.AppImage" | od -An -c | tr -d ' ')" = '177ELF' ] \
        || scheitere "DIST-008/AK1: InfVR-x86_64.AppImage ist kein ausführbares Programm"
    # DIST-008/AK5, AK6: Die Prüfsummen nennen jede Datei und stimmen.
    [ "$(awk '{print $2}' "$ziel/SHA256SUMS" | sed 's/^\*//' | sort)" = "$(namen "$v" | sort)" ] \
        || scheitere "DIST-008/AK6: SHA256SUMS nennt nicht genau die Dateien der Veröffentlichung"
    (cd "$ziel" && sha256sum --check --quiet --strict SHA256SUMS) >/dev/null 2>&1 \
        || scheitere "DIST-008/AK6: Prüfsummen in SHA256SUMS stimmen nicht mit den Dateien überein"
    # DIST-008/AK2: Jede Adresse der Form …/releases/latest/download/<Name> in der Anleitung
    # nennt eine Datei mit gleichbleibendem Namen, die jede Veröffentlichung enthält.
    for name in $(grep -ohE "$ADRESSE/[A-Za-z0-9._-]+" README.md docs/*.md compose.yaml 2>/dev/null | sed "s|$ADRESSE/||" | sort -u); do
        case "$name" in
            infvr_amd64.deb | InfVR-x86_64.AppImage | compose.yaml | infvr-server-x86_64-linux.tar.gz | SHA256SUMS) ;;
            *) scheitere "DIST-008/AK2: Die Anleitung nennt $ADRESSE/$name, aber die Veröffentlichung enthält keine Datei dieses Namens" ;;
        esac
    done
    # DIST-008/AK3: Der Ablauf lädt erst nach dem Trockenlauf hoch (der die Gesamtprüfung
    # und die Ende-zu-Ende-Prüfung der Pakete enthält).
    local ablauf=.github/workflows/release.yml
    [ -f "$ablauf" ] || scheitere "DIST-008/AK3: $ablauf fehlt"
    awk '
        /tools\/release\.sh/ && !lauf           { lauf = NR }
        /docker push|gh release|docker login/   { if (!hoch) hoch = NR }
        END { exit !(lauf && hoch && lauf < hoch) }' "$ablauf" \
        || scheitere "DIST-008/AK3: $ablauf lädt hoch, bevor der Trockenlauf bestanden ist"
}

zusammenstellen() {
    local v=$1
    local deb="dist/infvr_${v}_amd64.deb" appimage="dist/infvr_${v}_amd64.AppImage"
    local server="dist/infvr-server-${v}-x86_64-linux.tar.gz"
    [ -f "$deb" ] && [ -f "$appimage" ] || scheitere "Pakete der Version $v fehlen in dist/ (tools/pakete.sh baut sie)"
    [ -f "$server" ] || scheitere "Archiv des Server-Modus $v fehlt in dist/ (tools/server-archiv.sh baut es)"
    rm -rf "$ziel"
    mkdir -p "$ziel"
    cp "$deb" "$ziel/infvr_amd64.deb"
    cp "$deb" "$ziel/infvr_${v}_amd64.deb"
    cp "$appimage" "$ziel/InfVR-x86_64.AppImage"
    cp "$appimage" "$ziel/InfVR-${v}-x86_64.AppImage"
    chmod 755 "$ziel"/*.AppImage
    cp compose.yaml "$ziel/compose.yaml"
    cp "$server" "$ziel/infvr-server-x86_64-linux.tar.gz"
    cp "$server" "$ziel/infvr-server-${v}-x86_64-linux.tar.gz"
    (cd "$ziel" && sha256sum $(namen "$v") >SHA256SUMS)
    # gehört dem Eigentümer von dist; als root (Docker Desktop) bleibt es, wie es ist
    case "$(stat -c '%u' dist)" in 0) ;; *) chown -R "$(stat -c '%u:%g' dist)" "$ziel" 2>/dev/null ;; esac
    chmod -R a+rX "$ziel"
}

trockenlauf() {
    local marke=$1 v
    v=$(version)
    # DIST-008/AK4: Passt die Versionsmarke nicht zur Version des Quellstands, bricht der
    # Ablauf ab, bevor etwas gebaut oder veröffentlicht ist.
    [ "$marke" = "v$v" ] || scheitere "DIST-008/AK4: Versionsmarke $marke passt nicht zur Version $v des Quellstands (erwartet v$v). Nichts gebaut, nichts veröffentlicht."
    [ "$(sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' crates/app-tauri/tauri.conf.json | head -n1)" = "$v" ] \
        || scheitere "DIST-008/AK4: Version in crates/app-tauri/tauri.conf.json weicht von $v ab"
    . tools/lib.sh
    werkzeug "$0" "$marke"
    # DIST-008/AK3: erst die Gesamtprüfung samt Ende-zu-Ende-Prüfung der Pakete
    bash tools/test.sh || scheitere "DIST-008/AK3: Gesamtprüfung nicht bestanden – nichts wird veröffentlicht"
    # DIST-008/AK1: Das Image trägt die Versionsnummer und latest.
    docker tag infvr:test "$REGISTRY_IMAGE:$v" && docker tag infvr:test "$REGISTRY_IMAGE:latest" \
        || scheitere "Image ließ sich nicht benennen"
    pruefen "$v"
    [ "$(docker image inspect -f '{{.Id}}' "$REGISTRY_IMAGE:$v")" = "$(docker image inspect -f '{{.Id}}' "$REGISTRY_IMAGE:latest")" ] \
        || scheitere "DIST-008/AK1: Image mit Versionsnummer und latest sind nicht dasselbe"
    echo "OK: Trockenlauf für $marke – nichts hochgeladen. Bereit zur Veröffentlichung:"
    (cd "$ziel" && ls -1 | sed 's/^/  /')
    echo "  $REGISTRY_IMAGE:$v"
    echo "  $REGISTRY_IMAGE:latest"
}

case "${1:-}" in
    version) version ;;
    zusammenstellen)
        v=$(version)
        zusammenstellen "$v"
        pruefen "$v"
        echo "OK: Veröffentlichung $v in $ziel: Namen und Prüfsummen stimmen"
        ;;
    pruefen)
        pruefen "$(version)"
        echo "OK: Namen und Prüfsummen in $ziel stimmen"
        ;;
    v*) trockenlauf "$1" ;;
    *)
        echo "Aufruf: tools/release.sh <Versionsmarke, z. B. v$(version)> | zusammenstellen | pruefen | version"
        exit 2
        ;;
esac
