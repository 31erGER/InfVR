# Gemeinsamer Vorspann der Projektskripte (START-006). Einbinden mit
#
#   . "$(dirname "$0")/lib.sh"
#   werkzeug "$0" "$@"
#
# `werkzeug` startet das aufrufende Skript im Werkzeug-Container neu (container/
# tools.Dockerfile: Bash, Docker-Befehl mit Compose, curl, jq) und kehrt nur dort zurück.
# Auf dem Rechner ist damit nur Docker nötig; unter Windows ruft tools/werkzeug.ps1
# denselben Container auf, die Logik steht nur einmal (START-006/AK3, AK4).
#
# Danach stehen bereit:
#   SRC              Ort der Quellen aus Sicht des Docker-Dienstes, für -v "$SRC:/work/src"
#   fehler <Text>    Meldung, Ende der Protokolldatei $log, Exit-Code 1
#   stufe1 <Befehl>  Befehl in der Container-Umgebung Stufe 1 (Rust)
#   knoten <Befehl>  Befehl im Ordner frontend in einer Node-Umgebung

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
TOOLS_IMAGE=infvr-tools
STAGE1_IMAGE=infvr-test:stage1
NODE_IMAGE=node:26-trixie-slim

werkzeug() {
    if [ -n "${INFVR_WERKZEUG:-}" ]; then
        # Eingehängt wurde der Ordner vom Rechner aus; Geschwister-Container brauchen
        # denselben Ort, wie ihn der Docker-Dienst kennt.
        SRC=$(docker inspect "$(hostname)" --format \
            '{{range .Mounts}}{{if eq .Destination "/work/src"}}{{.Source}}{{end}}{{end}}' 2>/dev/null)
        [ -n "$SRC" ] || { echo "FEHLER: Ort der Quellen nicht ermittelbar (Docker-Socket eingehängt?)"; exit 1; }
        cd /work/src || exit 1
        # Eigentümer der Quellen: Was Geschwister dort ablegen, soll ihm gehören.
        BESITZER=$(stat -c '%u:%g' /work/src)
        return 0
    fi
    local script=$1
    shift
    # Git Bash und andere MSYS-Umgebungen unter Windows schreiben `-v /c/…:/work/src` als
    # Pfadliste in `C:\…;C:\…` um; Docker legte dann einen leeren Ordner „…;C“ an und hängte
    # ihn ein. Unter Windows ruft tools/werkzeug.ps1 denselben Container richtig auf.
    case "$(uname -s)" in
        MINGW* | MSYS* | CYGWIN*)
            echo "FEHLER: unter Windows nicht aus Git Bash starten, sondern: pwsh tools/werkzeug.ps1 $(basename "$script") $*"
            exit 1
            ;;
    esac
    command -v docker >/dev/null 2>&1 || { echo "FEHLER: Docker fehlt (https://docs.docker.com/engine/install/)"; exit 1; }
    docker build --quiet -t "$TOOLS_IMAGE" -f "$ROOT/container/tools.Dockerfile" "$ROOT/container" >/dev/null \
        || { echo "FEHLER: Werkzeug-Image ließ sich nicht bauen"; exit 1; }
    local commit=${INFVR_BUILD_COMMIT:-}
    if [ -z "$commit" ] && command -v git >/dev/null 2>&1; then
        commit=$(git -C "$ROOT" rev-parse --short HEAD 2>/dev/null || true)
    fi
    local tty=()
    if [ -t 0 ] && [ -t 1 ]; then tty=(-t); fi
    exec docker run --rm -i "${tty[@]}" --init \
        -v /var/run/docker.sock:/var/run/docker.sock \
        -v "$ROOT:/work/src" \
        -e INFVR_WERKZEUG=1 \
        -e "INFVR_BUILD_COMMIT=$commit" \
        "$TOOLS_IMAGE" bash "tools/$(basename "$script")" "$@"
}

log=$(mktemp)

# Bau-Revision (Git-Kurz-Commit) für Container- und Archiv-Bauten (DIST-022/AK2).
# Funktioniert auch im Werkzeug-Container ohne git-Binary durch Lesen von .git/HEAD.
bau_commit() {
    if [ -n "${INFVR_BUILD_COMMIT:-}" ]; then
        printf '%s\n' "$INFVR_BUILD_COMMIT"
        return 0
    fi
    if command -v git >/dev/null 2>&1; then
        git rev-parse --short HEAD 2>/dev/null || true
        return 0
    fi
    local gitdir=.git head ref sha=''
    if [ -f .git ]; then
        gitdir=$(sed -n 's/^gitdir: *//p' .git 2>/dev/null)
    fi
    [ -f "$gitdir/HEAD" ] || return 0
    head=$(tr -d '\r\n' <"$gitdir/HEAD" 2>/dev/null)
    case "$head" in
        ref:\ *)
            ref=${head#ref: }
            if [ -f "$gitdir/$ref" ]; then
                sha=$(tr -d '\r\n' <"$gitdir/$ref" 2>/dev/null)
            elif [ -f "$gitdir/packed-refs" ]; then
                sha=$(awk -v r="$ref" '$2 == r { print $1; exit }' "$gitdir/packed-refs" 2>/dev/null)
            fi
            ;;
        *) sha=$head ;;
    esac
    [ ${#sha} -ge 7 ] && printf '%s\n' "${sha:0:7}"
    return 0
}

# uebergib <Pfad…>: Was die Werkzeug-Umgebung (root) im Quellbaum anlegt, gehört danach dem
# Eigentümer der Quellen. Unter Docker Desktop erscheinen eingebundene Ordner als Eigentum
# dessen, der zugreift; dort entfällt der Schritt – ein ausdrücklich gesetzter Eigentümer
# sperrte die Bau-Container sonst aus.
uebergib() {
    [ "${BESITZER%%:*}" = 0 ] || chown -R "$BESITZER" "$@" 2>/dev/null
    return 0
}

fehler() {
    echo "FEHLER: $1"
    [ -s "$log" ] && tail -n "${2:-60}" "$log"
    exit 1
}

# Terminal an Geschwister-Container weiterreichen, wenn eines da ist.
tty_args() {
    if [ -t 0 ] && [ -t 1 ]; then echo "-it"; else echo "-i"; fi
}

baue_stufe1() {
    docker build --quiet -t "$STAGE1_IMAGE" -f container/stage1.Dockerfile container >"$log" 2>&1 \
        || fehler "Container-Umgebung Stufe 1 ließ sich nicht bauen" 30
}

# Quellen eingebunden; Build-Verzeichnis und Cargo-Cache in benannten Volumes, damit sie
# Läufe überdauern und nicht auf dem Rechner landen.
stufe1() {
    docker run --rm --init "$(tty_args)" \
        -v "$SRC:/work/src" -v infvr-target:/work/target -v infvr-cargo:/cargo-home \
        "$STAGE1_IMAGE" "$@"
}

# Node-Umgebung für die Oberfläche. Die Pakete liegen in einem Volume, getrennt von einem
# node_modules des Rechners (dort können Pakete eines anderen Betriebssystems liegen).
knoten() {
    docker run --rm --init -i --user "$BESITZER" -e HOME=/tmp \
        -v "$SRC:/work/src" -v infvr-node-modules:/work/src/frontend/node_modules \
        -w /work/src/frontend -e npm_config_cache=/work/src/frontend/node_modules/.npm-cache \
        "$NODE_IMAGE" "$@"
}

# Installiert die Pakete der Oberfläche, wenn sich package-lock.json geändert hat.
knoten_pakete() {
    docker run --rm -v infvr-node-modules:/nm "$NODE_IMAGE" chown "$BESITZER" /nm >"$log" 2>&1 \
        || fehler "Volume für die Pakete der Oberfläche" 10
    knoten sh -c '
        stand=node_modules/.infvr-stand
        if ! cmp -s package-lock.json "$stand" 2>/dev/null; then
            npm ci --no-audit --no-fund >/dev/null 2>&1 && cp package-lock.json "$stand"
        fi' >"$log" 2>&1 || fehler "Pakete der Oberfläche (npm ci)" 30
}
