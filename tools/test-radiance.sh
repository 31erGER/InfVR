#!/usr/bin/env bash
# Radiance-Adapter gegen ein echtes Radiance ohne GPU (ENG-003, ENG-012, ENG-016/AK2,
# ENG-023), außerhalb eines Containers gestartet wie nach dem Bezug über das Produkt.
#
#   tools/test-radiance.sh [<Version> | bezug]
#     ohne Angabe 2.7.0: Inhalt des Images stilldeadcode/radiance:<Version> (docker pull)
#     einmalig in ein Volume entpacken; dann erkennen, Schema lesen und eine erzeugte
#     Konfiguration mit `radiance --check` prüfen – mit dem Startskript der Vorlage.
#     "bezug" bezieht Radiance über den Dienst nach der Vorlage (Variante vorgebaut, lädt
#     rund 440 MB aus dem Netz), sucht nach Updates und entfernt es wieder.
# Unter Windows: pwsh tools/werkzeug.ps1 test-radiance.sh mit denselben Argumenten.
set -uo pipefail
. "$(dirname "$0")/lib.sh"
werkzeug "$0" "$@"

art=${1:-2.7.0}
baue_stufe1

if [ "$art" = bezug ]; then
    stufe1 cargo test -p infvr-daemon --test install_real radiance -- --ignored --nocapture >"$log" 2>&1 \
        || fehler "Bezug von Radiance" 60
    grep -o 'PAKET .*' "$log" | sed 's/^PAKET //'
    echo 'OK: Bezug von Radiance nach Vorlage (vorgebaut), Schema, Prüfung, Suche, vollständig entfernt'
    exit 0
fi

version=$art
image=stilldeadcode/radiance:$version
volume=infvr-radiance-$version
if ! docker run --rm -v "$volume:/r" "$STAGE1_IMAGE" test -e /r/.vollstaendig >/dev/null 2>&1; then
    docker pull --quiet "$image" >"$log" 2>&1 || fehler "Image $image nicht ladbar" 10
    behaelter=$(docker create "$image") || fehler "Behälter aus $image nicht anlegbar" 10
    docker volume rm "$volume" >/dev/null 2>&1
    docker export "$behaelter" \
        | docker run --rm -i --user 0 -v "$volume:/r" "$STAGE1_IMAGE" \
            sh -c 'tar -x -C /r && touch /r/.vollstaendig' >"$log" 2>&1
    status=$?
    docker rm "$behaelter" >/dev/null
    [ "$status" = 0 ] || fehler "Inhalt von $image ließ sich nicht entpacken" 20
fi

docker run --rm --init -v "$SRC:/work/src" -v infvr-target:/work/target -v infvr-cargo:/cargo-home \
    -v "$volume:/opt/radiance-image:ro" \
    -e INFVR_TEST_RADIANCE_ROOT=/opt/radiance-image -e INFVR_TEST_RADIANCE_VERSION="$version" \
    "$STAGE1_IMAGE" cargo test -p infvr-adapters --test radiance_real -- --ignored --test-threads 2 \
    >"$log" 2>&1 || fehler "Tests gegen Radiance $version" 60
bestanden=$(grep -oE '[0-9]+ passed' "$log" | awk '{ s += $1 } END { print s + 0 }')
echo "OK: Radiance $version ohne Container (Startskript der Vorlage): $bestanden Tests bestanden"
