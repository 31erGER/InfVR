#!/usr/bin/env bash
# Entwicklungsmodus mit einem Befehl (DEV-001, START-006): Dienst und Oberfläche laufen in
# Containern, die Oberfläche lädt bei Änderungen neu. Auf dem Rechner ist nur Docker nötig.
#
#   tools/dev.sh [--modelle <ordner>]… [--hf-cache <ordner>] [--hintergrund]
#   tools/dev.sh stop
#   tools/dev.sh pruefen         startet ihn mit eigenen Ports und Daten und prüft ihn
#                                (Teil der Gesamtprüfung)
#
#   --modelle <ordner>   Modellordner nur lesend unter /modelle/<name> einhängen (mehrfach);
#                        in der App unter „Modelle“ als Quelle hinterlegen
#   --hf-cache <ordner>  Hugging-Face-Cache des Rechners nur lesend einhängen; ohne Angabe
#                        ~/.cache/huggingface, falls vorhanden
#   --hintergrund        nach dem Start zurückkehren, statt der Ausgabe zu folgen
#   --port <n>           Port der Oberfläche auf dem Rechner (Vorgabe 5173)
#   --dienst-port <n>    Port des Dienstes auf dem Rechner (Vorgabe 8787)
#   --modell-port <n>    Port des Modell-Endpunkts auf dem Rechner (Vorgabe 8788, GW-001)
#
# Ohne --hintergrund folgt der Befehl der Ausgabe; Strg+C beendet Dienst und Oberfläche.
# Daten (Presets, Register, Katalog) liegen im Volume infvr-devdata. Die simulierte Engine
# ist unter /work/target/debug/mock-engine registrierbar.
# Unter Windows: pwsh tools/dev.ps1 mit denselben Argumenten.
set -uo pipefail
. "$(dirname "$0")/lib.sh"

# Auf dem Rechner: Ordner in vollständige Pfade wandeln, solange sie noch sichtbar sind.
if [ -z "${INFVR_WERKZEUG:-}" ]; then
    args=()
    hf=""
    while [ $# -gt 0 ]; do
        case "$1" in
            --modelle | --hf-cache)
                [ -d "${2:-}" ] || { echo "FEHLER: Ordner ${2:-} für $1 fehlt"; exit 1; }
                [ "$1" = --hf-cache ] && hf=1
                args+=("$1" "$(cd "$2" && pwd)")
                shift 2
                ;;
            *)
                args+=("$1")
                shift
                ;;
        esac
    done
    case " ${args[*]:-} " in
        *" stop "* | *" pruefen "*) ;;
        *) if [ -z "$hf" ] && [ -d "$HOME/.cache/huggingface" ]; then args+=(--hf-cache "$HOME/.cache/huggingface"); fi ;;
    esac
    set -- "${args[@]:-}"
fi
werkzeug "$0" "$@"

projekt=infvr-dev
port=5173
dienst_port=8787
modell_port=8788
daten=infvr-devdata
hintergrund=""
befehl=start
modelle=()
hf=""
while [ $# -gt 0 ]; do
    case "$1" in
        --modelle | --hf-cache | --port | --dienst-port | --modell-port)
            [ -n "${2:-}" ] || { echo "FEHLER: $1 braucht einen Wert"; exit 2; } ;;&
        --modelle) modelle+=("$2"); shift 2 ;;
        --hf-cache) hf=$2; shift 2 ;;
        --port) port=$2; shift 2 ;;
        --dienst-port) dienst_port=$2; shift 2 ;;
        --modell-port) modell_port=$2; shift 2 ;;
        --hintergrund) hintergrund=1; shift ;;
        stop | pruefen) befehl=$1; shift ;;
        "") shift ;;
        *) echo "Aufruf: tools/dev.sh [--modelle <ordner>]… [--hf-cache <ordner>] [--hintergrund] | stop | pruefen"; exit 2 ;;
    esac
done

zusatz=$(mktemp --suffix=.yaml)
# Docker Desktop reicht Änderungen an eingehängten Quellen nicht als Ereignis in den
# Container; dort sieht Vite regelmäßig nach, damit die Oberfläche trotzdem neu lädt.
abfragen=""
case "$(docker info --format '{{.OperatingSystem}}' 2>/dev/null)" in
    *"Docker Desktop"*) abfragen=1 ;;
esac
compose() {
    INFVR_SRC="$SRC" INFVR_BESITZER="$BESITZER" INFVR_DEV_PORT="$port" INFVR_DEV_DIENST_PORT="$dienst_port"         INFVR_DEV_MODELL_PORT="$modell_port" \
        INFVR_DEV_DATEN="$daten" INFVR_DEV_ABFRAGEN="$abfragen" \
        docker compose -p "$projekt" -f container/dev.compose.yaml -f "$zusatz" "$@"
}

# Modellordner und Cache als eigene Datei: nur lesend (START-006/AK5, MDL-003, MDL-004).
einhaengen() {
    {
        echo "services:"
        echo "  dienst:"
        if [ "${#modelle[@]}" -gt 0 ] || [ -n "$hf" ]; then
            echo "    volumes:"
            local ordner name
            for ordner in "${modelle[@]:-}"; do
                [ -n "$ordner" ] || continue
                name=${ordner%[/\\]}
                name=${name##*[/\\]}
                printf '      - { type: bind, source: %s, target: %s, read_only: true }\n' \
                    "$(jq -Rn --arg s "$ordner" '$s')" "$(jq -Rn --arg s "/modelle/$name" '$s')"
                echo "Modellordner $ordner -> /modelle/$name (nur lesend)" >&2
            done
            if [ -n "$hf" ]; then
                printf '      - { type: bind, source: %s, target: /home/infvr/.cache/huggingface, read_only: true }\n' \
                    "$(jq -Rn --arg s "$hf" '$s')"
                echo "Hugging-Face-Cache $hf -> /home/infvr/.cache/huggingface (nur lesend)" >&2
            fi
        else
            echo "    labels: {}"
        fi
    } >"$zusatz"
}

starten() {
    baue_stufe1
    local v
    for v in infvr-target infvr-cargo infvr-node-modules "$daten"; do
        docker volume create "$v" >/dev/null
    done
    # Die Volumes gehören den Benutzern der Container (Stufe 1: 1000, Oberfläche: Besitzer).
    docker run --rm -v "$daten:/d" -v infvr-node-modules:/nm "$NODE_IMAGE" \
        sh -c "chown 1000:1000 /d && chown $BESITZER /nm" >"$log" 2>&1 || fehler "Volumes vorbereiten" 10
    einhaengen
    echo "Entwicklungsmodus startet (der erste Build dauert einige Minuten) …"
    compose up -d --wait --wait-timeout 1200 >"$log" 2>&1 \
        || { compose logs --tail 40 >>"$log" 2>&1; fehler "Entwicklungsmodus startet nicht" 60; }
    # START-006/AK1: Der Befehl nennt die Adresse der Oberfläche.
    echo "OK: Dienst und Oberfläche laufen."
    echo "Oberfläche: http://127.0.0.1:$port"
}

case "$befehl" in
    stop)
        einhaengen 2>/dev/null
        compose down >"$log" 2>&1 || fehler "Entwicklungsmodus beenden" 20
        echo "OK: Entwicklungsmodus beendet"
        ;;
    start)
        starten
        if [ -z "$hintergrund" ]; then
            echo "Strg+C beendet Dienst und Oberfläche. (Im Hintergrund: --hintergrund, Ende mit tools/dev.sh stop)"
            trap 'compose down >/dev/null 2>&1; echo; echo "Entwicklungsmodus beendet"; exit 0' INT TERM
            compose logs -f --tail 5 &
            wait $!
        else
            echo "Beenden: tools/dev.sh stop"
        fi
        ;;
    pruefen)
        # Eigenes Projekt, eigene Ports und Daten: Ein laufender Entwicklungsmodus bleibt
        # unberührt. Als Modellordner dient ein Ordner der Quellen.
        projekt=infvr-dev-pruefung
        port=$(( 20000 + RANDOM % 20000 ))
        dienst_port=$(( port + 1 ))
        modell_port=$(( port + 2 ))
        daten=infvr-devdata-pruefung
        modelle=("$SRC/design")
        hf=""
        out=$(mktemp)
        trap 'compose down -v >/dev/null 2>&1; docker volume rm -f "$daten" >/dev/null 2>&1' EXIT
        (starten) >"$out" 2>&1 || { cat "$out"; exit 1; }
        # START-006/AK1: Dienst und Oberfläche laufen, die genannte Adresse stimmt.
        grep -qx "Oberfläche: http://127.0.0.1:$port" "$out" || { cp "$out" "$log"; fehler "START-006/AK1: der Befehl nennt die Adresse nicht" 10; }
        ui=$(compose ps -q oberflaeche)
        dienst=$(compose ps -q dienst)
        [ -n "$ui" ] && [ -n "$dienst" ] || fehler "START-006/AK1: Dienst oder Oberfläche läuft nicht"
        docker port "$ui" 5173/tcp | grep -qx "127.0.0.1:$port" || fehler "DEV-001/AK2: Oberfläche nicht nur an 127.0.0.1 veröffentlicht"
        docker port "$dienst" 8787/tcp | grep -qx "127.0.0.1:$dienst_port" || fehler "DEV-001/AK2: Dienst nicht nur an 127.0.0.1 veröffentlicht"
        docker port "$dienst" 8788/tcp | grep -qx "127.0.0.1:$modell_port" || fehler "GW-001/AK2: Modell-Endpunkt nicht nur an 127.0.0.1 veröffentlicht"
        # wie der Browser: Seite laden, dann die Schnittstelle über die Oberfläche ansprechen
        abruf() { docker run --rm --network "container:$ui" "$TOOLS_IMAGE" curl -fsS -H "Host: 127.0.0.1:$port" "$@"; }
        abruf http://127.0.0.1:5173/ 2>"$log" | grep -qi '<!doctype html' || fehler "START-006/AK1: Oberfläche antwortet nicht" 10
        abruf -H "Origin: http://127.0.0.1:$port" http://127.0.0.1:5173/api/hello 2>"$log" | jq -e '.version' >/dev/null \
            || fehler "START-006/AK1: die Oberfläche erreicht den Dienst nicht" 10
        # START-006/AK5: Der Modellordner ist eingehängt, und zwar nur lesend.
        docker exec "$dienst" sh -c 'test -d /modelle/design && ! touch /modelle/design/.schreibprobe 2>/dev/null' \
            || fehler "START-006/AK5: Modellordner fehlt unter /modelle/design oder ist beschreibbar"
        echo "OK: Entwicklungsmodus: Dienst und Oberfläche laufen mit einem Befehl, Adresse genannt, Modellordner nur lesend"
        ;;
esac
