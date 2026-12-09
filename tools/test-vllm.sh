#!/usr/bin/env bash
# Container-Umgebung Stufe 2: Tests gegen ein echtes vLLM ohne GPU (DEV-005/AK2, AK3, AK4).
# Auf dem Rechner ist nur Docker nötig.
#
#   tools/test-vllm.sh [latest | <Version> | bezug]
#     ohne Angabe die festgeschriebene Version aus container/stage2.Dockerfile;
#     "latest" zeigt früh, ob ein Update die Schema-Ermittlung bricht;
#     "bezug" bezieht vLLM nach der mitgelieferten Vorlage (Variante CPU) wie die App
#     (ENG-014) – lädt aus dem Netz und dauert einige Minuten; der Download-Cache von uv
#     liegt in einem Volume und beschleunigt Wiederholungen.
# Unter Windows: pwsh tools/test-vllm.ps1 mit denselben Argumenten.
set -uo pipefail
. "$(dirname "$0")/lib.sh"
werkzeug "$0" "$@"

art=${1:-}
version=""
[ -n "$art" ] && [ "$art" != bezug ] && version=$art
image=infvr-test:stage2${version:+-$version}

baue_stufe1
docker build --quiet -t "$image" -f container/stage2.Dockerfile \
    ${version:+--build-arg "VLLM_VERSION=$version"} container >"$log" 2>&1 \
    || fehler "Image für Stufe 2 ließ sich nicht bauen" 30

stufe2() {
    docker run --rm --init -v "$SRC:/work/src" -v infvr-target:/work/target -v infvr-cargo:/cargo-home "$@"
}

if [ "$art" = bezug ]; then
    stufe2 -v infvr-uvcache:/home/infvr/.cache/uv "$image" \
        cargo test -p infvr-daemon --test install_real vllm -- --ignored --nocapture >"$log" 2>&1 \
        || fehler "Bezug von vLLM" 60
    grep -o 'PAKET .*' "$log" | sed 's/^PAKET //'
    echo 'OK: Bezug von vLLM nach Vorlage (CPU), bestimmte Version, Suche, Aktualisierung, Zurückgehen, vollständig entfernt'
    exit 0
fi

installiert=$(docker run --rm "$image" /opt/vllm/bin/python -c "import importlib.metadata as m; print(m.version('vllm'))")
stufe2 "$image" cargo test -p infvr-adapters --test vllm_real -- --ignored --test-threads 2 >"$log" 2>&1 \
    || fehler "Tests gegen vLLM $installiert" 60
bestanden=$(grep -oE '[0-9]+ passed' "$log" | awk '{ s += $1 } END { print s + 0 }')
echo "OK: Stufe 2 mit vLLM $installiert: $bestanden Tests bestanden"
