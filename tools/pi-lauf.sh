#!/usr/bin/env bash
# Ablauf der Pi-Schleife im Node-Container (aufgerufen von tools/pi-schleife.sh; DEV-006/AK4,
# Spec v1.8 §4.1). Erwartet: Quellen unter /src, Debug-Bau unter /work/target/debug, Volume /pi.
#
#   Pi ─► Aufzeichner :8790 ─► Modell-Endpunkt :8788 (fester Name local-default)
#                                  └─► simulierte Engine :18001 (Modellname pi-modell)
#
# Geprüft wird: Pi endet ohne Fehler, hat das Werkzeug ausgeführt (ergebnis.txt mit festem
# Inhalt), hat die gestreamte Schlussantwort vollständig erhalten, und beide Anfragen sind bei
# der Engine bis auf das Feld „model“ unverändert angekommen.
#
# Einrichtung und Aufruf von Pi nach dessen Dokumentation (geprüft am 13.12.2026):
#   Paket, Installation   https://pi.dev/ (npm install -g --ignore-scripts …), README: Node ≥ 22.19
#   models.json           packages/coding-agent/docs/configuration.md, docs/models.md,
#                         docs/models-configuration.md (cost.* sind Pflicht)
#   -p, --provider, --model, --tools, --no-session, --offline   docs/cli.md
#   PI_CODING_AGENT_DIR, PI_OFFLINE                             docs/environment-variables.md
#   Werkzeug write {path, content}, relativ zum Arbeitsverzeichnis  src/core/tools/write.ts
#   (alle unter https://github.com/earendil-works/pi)
# Form der Anfragen an openai-completions (in der Doku nicht belegt) hier festgestellt, Pi 1.10.0:
# Felder max_completion_tokens, messages, model, store, stream (true), stream_options, tools;
# die zweite Anfrage trägt das Werkzeugergebnis mit der Kennung des Aufrufs.
set -uo pipefail
src=/src
bin=/work/target/debug
w=$(mktemp -d)
fail() {
    echo "FEHLER: $1"
    for datei in "$w"/*.log; do
        [ -s "$datei" ] && { echo "--- $(basename "$datei")"; tail -n 25 "$datei"; }
    done
    exit 1
}
for programm in infvr-daemon infvr-ctl mock-engine; do
    [ -x "$bin/$programm" ] || fail "$bin/$programm fehlt"
done

# --- Pi installieren (einziger Netzzugriff) ------------------------------------------
gewuenscht=${PI_VERSION:-1.10.0}
vorhanden=$( [ -x /pi/bin/pi ] && /pi/bin/pi --version 2>/dev/null | head -n1 )
if [ "${PI_NEU:-0}" = 1 ] || [ -z "$vorhanden" ] \
    || { [ "$gewuenscht" != latest ] && [ "$vorhanden" != "$gewuenscht" ]; }; then
    rm -rf /pi/bin /pi/lib
    npm install -g --ignore-scripts --no-fund --no-audit --prefix /pi \
        "@earendil-works/pi-coding-agent@$gewuenscht" >"$w/npm.log" 2>&1 \
        || fail "Pi ließ sich nicht installieren"
fi
pi_version=$(/pi/bin/pi --version 2>"$w/pi-version.log" | head -n1) || fail "pi --version"

# --- Dienst, Engine, fester Modellname -------------------------------------------------
export HOME=$w/home XDG_CONFIG_HOME=$w/config XDG_DATA_HOME=$w/data XDG_CACHE_HOME=$w/cache \
    XDG_STATE_HOME=$w/state XDG_RUNTIME_DIR=$w/run
mkdir -p "$HOME" "$XDG_RUNTIME_DIR" "$w/arbeit" && chmod 700 "$XDG_RUNTIME_DIR"
ctl() { "$bin/infvr-ctl" "$@" 2>>"$w/ctl.log"; }
# verbunden bleiben wie eine Oberfläche, damit der Dienst nicht wegen Leerlaufs endet
"$bin/infvr-ctl" hold </dev/null >"$w/hold.log" 2>&1 &
bis=$(( $(date +%s) + 15 ))
until ctl status >/dev/null; do
    [ "$(date +%s)" -lt "$bis" ] || fail "Dienst startet nicht"
    sleep 0.2
done
json() { node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>{const v=JSON.parse(s);console.log(eval("v"+process.argv[1]))})' "$1"; }
engine=$(ctl call engines.register "{\"program\":\"$bin/mock-engine\",\"name\":\"Pi-Schleife\",\"kind\":\"mock\"}" \
    | json '.installation.id') || fail "Engine nicht registriert"
preset=$(cat /proc/sys/kernel/random/uuid)
ctl call presets.save - >/dev/null <<EOF || fail "Preset nicht gespeichert"
{"preset": {"id": "$preset", "name": "Pi-Schleife", "engine_id": "$engine",
  "schema_version_snapshot": "", "updated_at": "", "default_for_model": true,
  "settings": {"model_ref": "/modelle/pi-modell",
    "values": {"--port": 18001, "--served-model-name": ["pi-modell"]},
    "env": {}, "secret_env": {},
    "raw_extra": ["--simulate-conversation", "$src/tools/pi-gespraech.txt",
                  "--record-bodies", "$w/engine", "--stream-delay-ms", "2"]}}}
EOF
ctl call settings.set '{"key":"gateway_port","value":8788}' >/dev/null || fail "Port des Endpunkts"
ctl call settings.set '{"key":"gateway_enabled","value":true}' >/dev/null || fail "Endpunkt einschalten"
ctl ziel "$preset" >/dev/null || fail "Ziel des festen Modellnamens"
name=$(ctl call settings.get | json '.settings.gateway_fixed_name')
[ -n "$name" ] && [ "$name" != undefined ] || fail "fester Modellname nicht ermittelbar"
bis=$(( $(date +%s) + 10 ))
until (exec 3<>/dev/tcp/127.0.0.1/8788) 2>/dev/null; do
    [ "$(date +%s)" -lt "$bis" ] || fail "Modell-Endpunkt lauscht nicht"
    sleep 0.2
done
node "$src/tools/pi-schleife.mjs" aufzeichnen 8790 8788 "$w/client" >"$w/aufzeichner.log" 2>&1 &
until (exec 3<>/dev/tcp/127.0.0.1/8790) 2>/dev/null; do sleep 0.1; done

# --- Pi -------------------------------------------------------------------------------
export PI_CODING_AGENT_DIR=$w/pi-agent PI_OFFLINE=1
mkdir -p "$PI_CODING_AGENT_DIR"
cat >"$PI_CODING_AGENT_DIR/models.json" <<EOF
{
  "providers": {
    "infvr": {
      "name": "InfVR",
      "baseUrl": "http://127.0.0.1:8790/v1",
      "api": "openai-completions",
      "apiKey": "keiner",
      "models": [
        { "id": "$name", "name": "InfVR $name",
          "cost": { "input": 0, "output": 0, "cacheRead": 0, "cacheWrite": 0 } }
      ]
    }
  }
}
EOF
(cd "$w/arbeit" && timeout 180 /pi/bin/pi --offline --no-session --provider infvr --model "$name" \
    --tools write -p "Lege mit dem Werkzeug write die Datei ergebnis.txt mit dem Inhalt „InfVR Pi-Schleife“ an.") \
    >"$w/pi.log" 2>"$w/pi-fehler.log"
ende=$?
[ "$ende" = 0 ] || fail "Pi endet mit Exit-Code $ende"

# --- Prüfung ----------------------------------------------------------------------------
[ -f "$w/arbeit/ergebnis.txt" ] || fail "Pi hat das Werkzeug nicht ausgeführt: ergebnis.txt fehlt"
[ "$(cat "$w/arbeit/ergebnis.txt")" = "InfVR Pi-Schleife" ] \
    || fail "ergebnis.txt hat nicht den Inhalt aus dem Werkzeugaufruf: $(head -c 200 "$w/arbeit/ergebnis.txt")"
grep -q 'Die Datei ergebnis.txt ist angelegt.' "$w/pi.log" || fail "Schlussantwort nicht vollständig bei Pi angekommen"
[ "$(ls "$w/client" | wc -l)" = 2 ] || fail "statt zwei Anfragen kamen $(ls "$w/client" | wc -l) von Pi"
for datei in "$w"/client/*.json; do
    [ "$(json '.stream' <"$datei")" = true ] || fail "Pi fragt nicht gestreamt an ($(basename "$datei"))"
done
grep -q 'call_infvr_pi_1' "$w/client/0001.json" || fail "die zweite Anfrage trägt das Werkzeugergebnis nicht (Kennung call_infvr_pi_1)"
node "$src/tools/pi-schleife.mjs" vergleichen "$w/client" "$w/engine" "$name" pi-modell >"$w/vergleich.log" \
    || { cat "$w/vergleich.log"; fail "Anfragen bei der Engine verändert"; }
sed 's/^/  /' "$w/vergleich.log"
echo "OK: Pi-Schleife mit Pi $pi_version über den festen Modellnamen „$name“: gestreamter Werkzeugaufruf ausgeführt, gestreamte Schlussantwort vollständig, Pi endet ohne Fehler (DEV-006/AK4)"
