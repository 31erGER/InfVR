#!/usr/bin/env bash
# Der Schnellstart der README, geprüft (START-001, START-002).
#
#   tools/schnellstart.sh form            Form der vier Wege prüfen (START-001/AK1 bis AK4)
#   tools/schnellstart.sh befehle <weg>   Befehle eines Wegs wörtlich ausgeben (server, deb,
#                                         appimage, container), je Zeile einer
#   tools/schnellstart.sh container       Container-Weg ausführen: Befehle aus der README
#                                         gegen das gebaute Image (START-002/AK1)
#
# Die Wege .deb und AppImage führt tools/fresh-start.sh auf frischen Distributionen aus, den
# Weg „Eigenständiges Programm“ tools/server-frisch.sh; beide holen die Befehle hier ab. Vor einer Veröffentlichung gibt es die Dateien nur lokal:
#   INFVR_DOWNLOAD   ersetzt die Download-Adresse (nur ihren Anfang, START-002/AK3)
#   INFVR_PROFIL     ersetzt das Profil des Container-Wegs, wo die GPU fehlt
# Sonst bleiben die Befehle unverändert.
#   INFVR_README     andere Datei statt README.md (für die Gegenprobe)
#
# Erfolg: eine Zeile. Fehler: nur die nötige Ausgabe, Exit-Code != 0.
# `form` und `befehle` brauchen nur Bash und awk; `container` braucht Docker.
set -uo pipefail
ADRESSE='https://github.com/31erGER/InfVR/releases/latest/download'
README=${INFVR_README:-README.md}

# Zerlegt den Abschnitt „Schnellstart“: je Zeile Weg, Art (voraussetzung, befehl, text,
# block) und Inhalt, durch Tabulator getrennt.
teile() {
    awk '
        /^## /  { drin = ($0 ~ /^## Schnellstart/); weg = ""; next }
        !drin   { next }
        /^### / {
            weg = ""
            if ($0 ~ /\.deb/) weg = "deb"
            else if ($0 ~ /AppImage/) weg = "appimage"
            else if ($0 ~ /Container/) weg = "container"
            else if ($0 ~ /Eigenständiges Programm/) weg = "server"
            next
        }
        weg == "" { next }
        /^```/  { code = !code; if (code) print weg "\tblock\t"; next }
        code    { print weg "\tbefehl\t" $0; next }
        /^[ \t]*$/ { next }
        /^Voraussetzung:/ { print weg "\tvoraussetzung\t" $0; next }
        { print weg "\ttext\t" $0 }
    ' "$README"
}

zahl() { awk -F'\t' -v w="$1" -v a="$2" '$1 == w && $2 == a' "$teile" | wc -l; }

form() {
    [ -f "$README" ] || { echo "FEHLER: $README fehlt"; return 1; }
    teile=$(mktemp)
    teile >"$teile"
    local weg fehler=0
    melde() { echo "FEHLER: Schnellstart ${weg:+„$weg“ }in $README: $1"; fehler=1; }

    for weg in server deb appimage container; do
        # START-001/AK1: eine Zeile Voraussetzung, höchstens drei Befehle mit je höchstens
        # 100 Zeichen, ein Satz, was danach zu tun ist – in dieser Reihenfolge.
        [ "$(zahl "$weg" block)" = 1 ] || { melde "genau ein Block mit Befehlen erwartet"; continue; }
        [ "$(zahl "$weg" voraussetzung)" = 1 ] || melde "genau eine Zeile „Voraussetzung: …“ erwartet"
        local n
        n=$(zahl "$weg" befehl)
        [ "$n" -ge 1 ] && [ "$n" -le 3 ] || melde "$n Befehle, erlaubt sind 1 bis 3"
        awk -F'\t' -v w="$weg" '$1 == w && $2 == "befehl" && length($3) > 100 { print $3; bad = 1 } END { exit bad }' "$teile" >/dev/null \
            || melde "ein Befehl hat mehr als 100 Zeichen"
        # START-001/AK4: nichts als diese drei Teile – Optionen und Sonderfälle stehen in
        # der Installationsanleitung.
        [ "$(zahl "$weg" text)" = 1 ] || melde "genau ein Satz nach den Befehlen erwartet, keine weiteren Erläuterungen"
        awk -F'\t' -v w="$weg" '$1 == w { printf "%s ", $2 }' "$teile" \
            | grep -qE '^voraussetzung block (befehl )+text $' || melde "Reihenfolge: Voraussetzung, Befehle, ein Satz"
        awk -F'\t' -v w="$weg" '$1 == w && $2 == "text" { print $3 }' "$teile" \
            | grep -qE '^(Dann|Danach) [^.!?]*([.!?][^ ][^.!?]*)*\.$' || melde "der Satz danach beginnt mit „Dann“ oder „Danach“ und ist ein einzelner Satz"
        # START-001/AK3: kein Befehl setzt PowerShell, Rust oder Node voraus
        if awk -F'\t' -v w="$weg" '$1 == w && $2 == "befehl" { print $3 }' "$teile" \
            | grep -qwE 'pwsh|powershell|cargo|rustc|rustup|npm|npx|node'; then
            melde "ein Befehl setzt PowerShell, Rust oder Node voraus"
        fi
    done
    weg=""
    # START-001/AK2: Der Schnellstart steht vor allen Angaben für Mitentwickler; die stehen
    # in einem eigenen Dokument.
    [ "$(grep -m1 '^## ' "$README")" = "## Schnellstart" ] || melde "„## Schnellstart“ muss der erste Abschnitt sein"
    if grep -nwE 'cargo|npm|pwsh|tools/[a-z-]+\.(sh|ps1)' "$README" >/dev/null; then
        melde "Angaben für Mitentwickler gehören nach docs/entwicklung.md"
    fi
    grep -q 'docs/entwicklung\.md' "$README" && [ -f docs/entwicklung.md ] || melde "Verweis auf docs/entwicklung.md fehlt"
    # START-001/AK4: Der Schnellstart verweist auf die Installationsanleitung.
    awk '/^## /{ drin = ($0 ~ /^## Schnellstart/) } drin' "$README" | grep -q 'docs/installation\.md' \
        && [ -f docs/installation.md ] || melde "der Schnellstart verweist nicht auf docs/installation.md"
    rm -f "$teile"
    return "$fehler"
}

befehle() {
    local weg=$1
    teile | awk -F'\t' -v w="$weg" '$1 == w && $2 == "befehl" { print $3 }' \
        | sed "s|$ADRESSE|${INFVR_DOWNLOAD:-$ADRESSE}|" \
        | if [ "$weg" = container ] && [ -n "${INFVR_PROFIL:-}" ]; then
            sed -E "s/--profile +(amd|nvidia|cpu)/--profile $INFVR_PROFIL/"
        else
            cat
        fi
}

container() {
    . tools/lib.sh
    werkzeug "$0" container
    form || exit 1
    local image=${INFVR_IMAGE:-infvr:test}
    # nicht lokal: Das Aufräumen läuft beim Ende des Skripts, nach dem Ende dieser Funktion
    docker image inspect "$image" >/dev/null 2>&1 || fehler "Image $image fehlt (zuerst tools/image.sh)"
    [ -f dist/release/compose.yaml ] || fehler "dist/release/compose.yaml fehlt (zuerst tools/release.sh zusammenstellen)"
    # Frische Umgebung: leerer Ordner, eigenes Compose-Projekt mit eigenen Volumes. Das
    # Image ist das gebaute; die Dateien der Veröffentlichung liegen lokal (START-002/AK3).
    ordner=$(mktemp -d)
    export COMPOSE_PROJECT_NAME="infvr-schnellstart-$$" INFVR_IMAGE="$image"
    export INFVR_DOWNLOAD="file://$PWD/dist/release" INFVR_PROFIL=cpu
    mapfile -t zeilen < <(befehle container)
    [ "${#zeilen[@]}" -ge 1 ] || fehler "keine Befehle für den Container-Weg in $README"
    aufraeumen() { (cd "$ordner" 2>/dev/null && docker compose --profile cpu down -v >/dev/null 2>&1); rm -rf "$ordner"; }
    trap aufraeumen EXIT

    local versuch befehl ok hinweis=""
    for versuch in 1 2 3; do
        ok=1
        for befehl in "${zeilen[@]}"; do
            if ! (cd "$ordner" && bash -c "$befehl") >"$log" 2>&1; then ok=0; break; fi
        done
        [ "$ok" = 1 ] && break
        # Ist der Vorgabe-Port auf diesem Rechner belegt (etwa vom Entwicklungsmodus),
        # weicht die Prüfung über die dafür vorgesehene Variable aus.
        grep -qiE 'port is already allocated|address already in use|Ports are not available' "$log" && [ "$versuch" -lt 3 ] \
            || fehler "START-002/AK2: Befehl der README scheitert: $befehl" 30
        (cd "$ordner" && docker compose --profile cpu down -v >/dev/null 2>&1)
        export INFVR_PORT=$(( 20000 + RANDOM % 20000 ))
        export INFVR_MODELL_PORT=$(( INFVR_PORT + 1 ))
        hinweis=" (Vorgabe-Port belegt, geprüft mit Port $INFVR_PORT)"
    done

    # START-002/AK1: Die Anwendung läuft – Zustandsprüfung des Containers und Oberfläche
    # unter der Adresse, die der Satz nach den Befehlen nennt.
    local id port=${INFVR_PORT:-8787}
    id=$(cd "$ordner" && docker compose ps -q | head -n1)
    [ -n "$id" ] || fehler "START-002/AK1: nach den Befehlen läuft kein Container" 20
    local bis=$(( $(date +%s) + 60 ))
    until [ "$(docker inspect -f '{{.State.Health.Status}}' "$id" 2>/dev/null)" = healthy ]; do
        [ "$(date +%s)" -lt "$bis" ] || { docker logs "$id" >"$log" 2>&1; fehler "START-002/AK1: Container wird nicht bereit" 30; }
        sleep 0.5
    done
    docker run --rm --network "container:$id" "$TOOLS_IMAGE" \
        curl -fsS -H "Host: 127.0.0.1:$port" http://127.0.0.1:8787/ 2>"$log" | grep -qi '<!doctype html' \
        || fehler "START-002/AK1: Oberfläche antwortet nicht" 10
    echo "OK: Schnellstart Container: ${#zeilen[@]} Befehle aus der README ausgeführt, Oberfläche erreichbar$hinweis"
}

cd "$(dirname "$0")/.." || exit 1
case "${1:-}" in
    form)
        form || exit 1
        echo "OK: Schnellstart in $README: vier Wege, je höchstens drei Befehle"
        ;;
    befehle)
        case "${2:-}" in server | deb | appimage | container) befehle "$2" ;; *) echo "Aufruf: schnellstart.sh befehle server|deb|appimage|container"; exit 2 ;; esac
        ;;
    container) container ;;
    *)
        echo "Aufruf: tools/schnellstart.sh form | befehle <weg> | container"
        exit 2
        ;;
esac
