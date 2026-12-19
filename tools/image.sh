#!/usr/bin/env bash
# Baut das Container-Image der Anwendung und prüft es (DIST-011, DIST-013, DIST-014,
# DIST-015). Braucht nur Docker; Teil der Gesamtprüfung (tools/test.sh).
#
#   tools/image.sh            bauen und prüfen
#   tools/image.sh bauen      nur bauen (Image infvr:test)
#
# Die Prüfungen laufen ohne GPU; der Container selbst startet ohne Netz. Die simulierte
# Engine für die Bezugsprüfung stammt aus der Container-Umgebung Stufe 1 (Volume
# infvr-target), die zuvor gebaut sein muss.
# Erfolg: knappe Zusammenfassung. Fehler: nur die nötige Ausgabe, Exit-Code != 0.
set -uo pipefail
. "$(dirname "$0")/lib.sh"
werkzeug "$0" "$@"

IMAGE=${INFVR_IMAGE:-infvr:test}
NEU=infvr:test-neuer
lauf="infvr-pruef-$$"
c="$lauf-c"
vol="$lauf-daten"
out=$(mktemp)

aufraeumen() {
    docker rm -f "$c" "$c-2" "$c-geraete" "$c-desktop" >/dev/null 2>&1
    docker compose -p "$lauf" -f compose.yaml --profile cpu down -v >/dev/null 2>&1
    docker volume rm -f "$vol" "$vol-modelle" >/dev/null 2>&1
    docker image rm -f "$NEU" >/dev/null 2>&1
}
trap aufraeumen EXIT

bauen() {
    local commit
    commit=$(git rev-parse --short HEAD 2>/dev/null || true)
    DOCKER_BUILDKIT=1 docker build --build-arg "INFVR_BUILD_COMMIT=$commit" -t "$IMAGE" -f container/Dockerfile . >"$log" 2>&1 \
        || fehler "Image ließ sich nicht bauen" 60
}

# rpc <Container> <Methode> [<Parameter als JSON>]: Ergebnis auf stdout
rpc() {
    local body antwort
    body=$(jq -cn --arg m "$2" --argjson p "${3:-null}" '{method: $m, params: $p}')
    antwort=$(docker exec -i "$1" curl -fsS -X POST -H 'content-type: application/json' \
        --data-binary @- http://127.0.0.1:8787/api/rpc <<<"$body" 2>>"$log") || return 1
    if ! jq -e 'has("Ok")' >/dev/null 2>&1 <<<"$antwort"; then
        echo "$2: $antwort" >>"$log"
        return 1
    fi
    jq -c '.Ok' <<<"$antwort"
}

# warte <Sekunden> <Befehl…>: wiederholt, bis der Befehl gelingt
warte() {
    local bis=$(( $(date +%s) + $1 ))
    shift
    until "$@" >/dev/null 2>&1; do
        [ "$(date +%s)" -lt "$bis" ] || return 1
        sleep 0.3
    done
}

gesund() { [ "$(docker inspect -f '{{.State.Health.Status}}' "$1" 2>/dev/null)" = healthy ]; }

# Benutzer eines Prozesses im Container, vom Rechner aus gesehen
benutzer_von() { docker top "$1" -eo pid,uid,comm | awk -v p="$2" '$3 == p {print $2}' | sort -u; }

pruefe_inhalt() {
    # DIST-011/AK1: keine Engine, kein Python und kein Python-Paket einer Engine
    docker run --rm --network none --entrypoint sh "$IMAGE" -c '
        for programm in python3 python pip vllm radiance; do
            if command -v "$programm" >/dev/null 2>&1; then echo "vorhanden: $programm"; exit 1; fi
        done
        if find / -xdev \( -name site-packages -o -name dist-packages \) -print 2>/dev/null | grep -q .; then
            echo "Python-Pakete im Image"; exit 1
        fi' >"$log" 2>&1 || fehler "DIST-011/AK1: Das Image enthält eine Engine oder Python" 10

    # DIST-011/AK1: die Werkzeuge der mitgelieferten Rezepte – Prüfbefehle der
    # Voraussetzungen für den Bezug und die Programme der Schritte (ohne jene, die der
    # Bezug selbst anlegt).
    # Ausgenommen (DIST-011/AK1): Varianten, die aus dem Quellcode mit der Werkzeugkette
    # einer GPU bauen; im Image gilt für sie die vorgebaute Variante (Spec v1.5 §4).
    local ausgenommen=' radiance:quellcode '
    local werkzeuge
    local rezept
    werkzeuge=$(for rezept in crates/adapters/assets/*-recipe.toml; do
        awk -v aus="$ausgenommen" -v engine="$(basename "$rezept" -recipe.toml)" '
        function gilt(v) { return index(aus, " " engine ":" v " ") == 0 }
        # Voraussetzung am Ende ihres Blocks ausgeben: erst dann sind alle Felder gelesen
        function voraussetzung() {
            if (pre && check != "" && install) {
                if (vars == "") { print check; return }
                n = split(vars, v, "\"")
                for (i = 2; i <= n; i += 2) if (gilt(v[i])) { print check; return }
            }
        }
        /^\[\[prerequisites\]\]/ { voraussetzung(); pre = 1; check = ""; install = 0; vars = ""; next }
        /^\[\[variants\]\]/      { voraussetzung(); pre = 0; variante = ""; next }
        /^\[/ && !/^\[prerequisites\./ { voraussetzung(); pre = 0; next }
        pre && /^check = \[/            { split($0, t, "\""); check = t[2]; next }
        pre && /^needed_for = .*"install"/ { install = 1; next }
        pre && /^variants = \[/          { vars = $0; next }
        !pre && /^id = "/               { split($0, t, "\""); if (variante == "") variante = t[2]; next }
        /^run = \["[^{]/ && gilt(variante) { split($0, t, "\""); print t[2] }
        END { voraussetzung() }
        ' "$rezept"
    done | sort -u)
    [ -n "$werkzeuge" ] || fehler "keine Werkzeuge aus den Rezepten gelesen"
    # shellcheck disable=SC2086
    docker run --rm --network none --entrypoint sh "$IMAGE" -c '
        for programm in "$@" git curl; do
            command -v "$programm" >/dev/null 2>&1 || { echo "fehlt: $programm"; exit 1; }
        done
        test -s /etc/ssl/certs/ca-certificates.crt || { echo "fehlt: Zertifikate"; exit 1; }
    ' sh $werkzeuge >"$log" 2>&1 || fehler "DIST-011/AK1: Werkzeug eines Rezepts fehlt im Image" 10

    # DIST-011/AK5: Größe messen
    groesse=$(( $(docker image inspect -f '{{.Size}}' "$IMAGE") / 1000000 ))
    [ "$groesse" -lt 400 ] || fehler "DIST-011/AK5: Image hat $groesse MB, Ziel sind unter 400 MB"

    # DIST-014/AK1, DIST-016/AK1: dieselben Variablen wie die Desktop-Pakete, alles unter /daten
    docker image inspect -f '{{range .Config.Env}}{{println .}}{{end}}' "$IMAGE" >"$out"
    for erwartet in INFVR_CONFIG_DIR=/daten/config INFVR_DATA_DIR=/daten/data \
        INFVR_CACHE_DIR=/daten/cache INFVR_STATE_DIR=/daten/state INFVR_CONTAINER=1 \
        INFVR_SECRET_STORE=environment; do
        grep -qx "$erwartet" "$out" || fehler "DIST-014/AK1: $erwartet fehlt in der Umgebung des Image"
    done
}

pruefe_layout() {
    # DIST-014/AK2: Ein Verzeichnis im Layout der Desktop-Pakete ist im Container lesbar.
    # Es entsteht hier von denselben Programmen mit den Vorgaben des Desktops
    # (~/.config/infvr, ~/.local/share/infvr) und wird dann als /daten/config und
    # /daten/data in das Datenvolumen kopiert, wie es ein Anwender beim Umzug täte.
    docker volume create "$vol" >/dev/null
    docker volume create "$vol-modelle" >/dev/null
    local modell='{"architectures": ["Qwen3ForCausalLM"], "hidden_size": 64, "num_hidden_layers": 2,
        "num_attention_heads": 4, "vocab_size": 100, "max_position_embeddings": 32768, "torch_dtype": "bfloat16"}'
    docker run --rm -i --network none -v "$vol-modelle:/modelle" --entrypoint sh "$IMAGE" -c '
        mkdir -p /modelle/pruefmodell && cd /modelle/pruefmodell || exit 1
        cat >config.json
        head -c 100 /dev/zero >model.safetensors' <<<"$modell" >"$log" 2>&1 || fehler "Prüfmodell anlegen" 10
    docker run -d --name "$c-desktop" --network none -v "$vol:/ziel" -v "$vol-modelle:/modelle:ro" \
        --entrypoint sh "$IMAGE" -c '
        unset INFVR_CONFIG_DIR INFVR_DATA_DIR INFVR_CACHE_DIR INFVR_STATE_DIR INFVR_RUNTIME_DIR
        export HOME=/desk XDG_RUNTIME_DIR=/tmp/lauf
        mkdir -p /desk /tmp/lauf && chmod 700 /tmp/lauf
        exec infvr-server' >"$log" 2>&1 || fehler "Container mit Desktop-Vorgaben startet nicht"
    warte 40 gesund "$c-desktop" || { docker logs "$c-desktop" >"$log" 2>&1; fehler "Container mit Desktop-Vorgaben wird nicht bereit" 30; }
    rpc "$c-desktop" catalog.add '{"path": "/modelle/pruefmodell"}' >/dev/null || fehler "catalog.add" 10
    rpc "$c-desktop" presets.save '{"preset": {"id": "0b0e3c52-55f7-4f3e-8a55-3d1e5a7c9e11", "name": "Vom Desktop",
        "engine_id": "5a3c1f0a-1111-4222-8333-444455556666", "schema_version_snapshot": "", "updated_at": "",
        "settings": {"model_ref": "/modelle/pruefmodell", "values": {}, "env": {}, "raw_extra": [], "secret_env": {}}}}' \
        >/dev/null || fehler "presets.save" 10
    docker exec "$c-desktop" sh -c '
        test -d /desk/.config/infvr || { echo "kein ~/.config/infvr"; ls -la /desk; exit 1; }
        cp -a /desk/.config/infvr /ziel/config || exit 1
        if [ -d /desk/.local/share/infvr ]; then cp -a /desk/.local/share/infvr /ziel/data || exit 1; fi
        chown -R 1000:1000 /ziel' >"$log" 2>&1 || fehler "DIST-014/AK2: Desktop-Verzeichnis nicht im erwarteten Layout" 10
    docker rm -f "$c-desktop" >/dev/null
}

pruefe_start() {
    # DIST-011/AK3: ohne Netz und ohne GPU, bereit laut Zustandsprüfung
    docker run -d --name "$c" --network none -v "$vol:/daten" -v "$vol-modelle:/modelle:ro" \
        -v infvr-target:/pruef:ro "$IMAGE" >"$log" 2>&1 || fehler "Container startet nicht"
    warte 40 gesund "$c" || { docker logs "$c" >"$log" 2>&1; fehler "DIST-011/AK3: Container wird nicht bereit" 30; }

    # DIST-014/AK2: Presets und Katalog aus dem Desktop-Verzeichnis sind da
    rpc "$c" presets.list >"$out" || fehler "presets.list" 10
    jq -e '[.groups[].presets[].name] | index("Vom Desktop") != null' "$out" >/dev/null \
        || { cp "$out" "$log"; fehler "DIST-014/AK2: Preset aus dem Desktop-Verzeichnis fehlt im Container" 5; }
    katalog_gelesen() { rpc "$c" catalog.list >"$out" && jq -e '.scan.running == false' "$out"; }
    warte 20 katalog_gelesen || fehler "catalog.list: Einlesen endet nicht" 10
    jq -e '[.items[].name] | index("pruefmodell") != null' "$out" >/dev/null \
        || { cp "$out" "$log"; fehler "DIST-014/AK2: Katalogeintrag aus dem Desktop-Verzeichnis fehlt im Container" 5; }
    # START-003/AK5: Der Dienst nennt Betriebsart und Ort der eingehängten Modellordner
    rpc "$c" system.info >"$out" || fehler "system.info" 10
    jq -e '.container == true and .model_root == "/modelle"' "$out" >/dev/null \
        || { cp "$out" "$log"; fehler "START-003/AK5: Auskunft über Betriebsart und Modellordner stimmt nicht" 5; }

    # DIST-011/AK2: der Dienst läuft nicht als root
    local uid
    uid=$(benutzer_von "$c" infvr-server)
    [ -n "$uid" ] && [ "$uid" != 0 ] || fehler "DIST-011/AK2: infvr-server läuft als Benutzer '$uid'"

    # DIST-012/AK1, AK2: Oberfläche und Schnittstelle auf demselben Port, ohne Quellcode
    docker exec "$c" curl -fsS http://127.0.0.1:8787/ >"$out" 2>"$log" \
        && grep -qi '<!doctype html' "$out" || fehler "DIST-012/AK1: Oberfläche antwortet nicht"
    rpc "$c" status >"$out" || fehler "DIST-012/AK1: Schnittstelle antwortet nicht"
    [ "$(jq -r '.state.state' "$out")" = idle ] || fehler "unerwarteter Zustand: $(cat "$out")"

    # DIST-015/AK1: fremder Host wird auch am gebauten Image abgewiesen
    local code
    code=$(docker exec "$c" curl -s -o /dev/null -w '%{http_code}' -H 'Host: fremd.example' \
        http://127.0.0.1:8787/api/hello)
    [ "$code" = 403 ] || fehler "DIST-015/AK1: fremder Host erhält $code statt 403"
    # DIST-015/AK3: ohne Compose-Datei und ohne Schlüssel warnt der Start
    docker logs "$c" >"$out" 2>&1
    grep -q 'INFVR_ZUGANG' "$out" || fehler "DIST-015/AK3: Warnung beim Start fehlt"

    # START-005/AK2, AK4: Systemprüfung im Container über den Befehl
    docker exec -u "$uid" "$c" infvr-ctl check >"$out" 2>"$log" \
        || { cat "$out" >>"$log"; fehler "START-005/AK4: infvr-ctl check meldet Fehler" 40; }
    for erwartet in 'Server-Modus' 'im Container' '/daten/config' '/daten/data' \
        'keine GPU-Geräte durchgereicht' 'Geheimnisse von außen'; do
        grep -q "$erwartet" "$out" || { cp "$out" "$log"; fehler "START-005/AK2: Systemprüfung ohne '$erwartet'" 40; }
    done

    # DIST-014/AK1: Geschrieben wird unter /daten; außerhalb nur Flüchtiges.
    rpc "$c" settings.set '{"key": "session_logs", "value": true}' >/dev/null || fehler "settings.set"
    docker exec "$c" test -f /daten/config/settings.toml || fehler "DIST-014/AK1: Einstellungen nicht unter /daten/config"
    # (/pruef ist der Einhängepunkt dieser Prüfung, den Docker anlegt.)
    docker diff "$c" | awk '{print $2}' | grep -Ev '^/(run|tmp)(/|$)|^/pruef$' >"$log"
    [ ! -s "$log" ] || fehler "DIST-014/AK1: Die Anwendung schreibt außerhalb von /daten" 20
}

pruefe_bezug() {
    # DIST-011/AK4: Bezug über die Anwendung in das Datenvolumen; nach dem Wechsel des
    # Image ist die Engine weiter registriert und startbar. Ohne Netz, mit der
    # simulierten Engine und einem Rezept, das sie in das Datenverzeichnis kopiert.
    docker exec "$c" test -x /pruef/debug/mock-engine \
        || fehler "simulierte Engine fehlt im Volume infvr-target (zuerst tools/test.sh kurz)"
    local rezept
    rezept='format = 1
engine = "mock"
title = "Simulierte Engine"

[[variants]]
id = "lokal"
title = "Lokal"
source = "lokal (Prüfung)"
program = "{dir}/bin/mock-engine"

[[variants.steps]]
title = "Verzeichnis anlegen"
run = ["mkdir", "-p", "{dir}/bin"]

[[variants.steps]]
title = "Programm kopieren"
run = ["cp", "/pruef/debug/mock-engine", "{dir}/bin/mock-engine"]
'
    rpc "$c" recipes.save "$(jq -cn --arg t "$rezept" '{kind: "mock", text: $t}')" >/dev/null \
        || fehler "recipes.save"
    rpc "$c" engines.install '{"kind": "mock", "variant": "lokal"}' >/dev/null || fehler "engines.install"
    bezogen() { [ "$(rpc "$c" status | jq -r '.job.state.state')" = succeeded ]; }
    warte 30 bezogen || { rpc "$c" status >>"$log"; fehler "DIST-011/AK4: Bezug endet nicht erfolgreich" 20; }
    local id programm
    id=$(rpc "$c" engines.list | jq -r '.[0].id')
    programm=$(rpc "$c" engines.list | jq -r '.[0].program')
    case "$programm" in /daten/data/engines/*) ;; *) fehler "DIST-011/AK4: Engine liegt nicht im Datenvolumen: $programm" ;; esac
    docker rm -f "$c" >/dev/null

    # „neueres“ Image: anderer Stand, dasselbe Datenvolumen, ohne die Quelle der Engine
    printf 'FROM %s\nLABEL infvr.pruefung=neuer\n' "$IMAGE" | docker build -q -t "$NEU" - >"$log" 2>&1 \
        || fehler "zweites Image ließ sich nicht bauen" 20
    docker run -d --name "$c-2" --network none -v "$vol:/daten" "$NEU" >"$log" 2>&1 || fehler "zweiter Container startet nicht"
    warte 40 gesund "$c-2" || fehler "DIST-011/AK4: Container mit neuem Image wird nicht bereit"
    [ "$(rpc "$c-2" engines.list | jq -r '.[0].id')" = "$id" ] || fehler "DIST-011/AK4: Engine nach Wechsel des Image nicht mehr registriert"
    local preset
    preset=$(jq -cn --arg e "$id" '{preset: {id: "7f8a2f0e-4a1e-4e0b-9d0c-0d5f6f1a2b3c", name: "Prüfung",
        engine_id: $e, schema_version_snapshot: "", updated_at: "",
        settings: {model_ref: "org/modell", values: {"--port": 18000, "--host": "127.0.0.1"},
                   env: {}, raw_extra: [], secret_env: {}}}}')
    rpc "$c-2" server.start "$preset" >/dev/null || fehler "DIST-011/AK4: Engine startet nach Wechsel des Image nicht" 20
    bereit() { [ "$(rpc "$c-2" status | jq -r '.state.state')" = ready ]; }
    warte 30 bereit || { rpc "$c-2" status >>"$log"; fehler "DIST-011/AK4: Engine wird nicht bereit" 20; }
    # DIST-011/AK2: auch die Engine läuft nicht als root
    local uid
    uid=$(benutzer_von "$c-2" mock-engine)
    [ -n "$uid" ] && [ "$uid" != 0 ] || fehler "DIST-011/AK2: Engine läuft als Benutzer '$uid'"
    rpc "$c-2" stop >/dev/null || fehler "stop"
    docker rm -f "$c-2" >/dev/null
}

pruefe_geraete() {
    # DIST-013/AK6: nachgebildete Gerätedateien mit fremden Gruppennummern. Der
    # Startschritt nimmt den Benutzer des Dienstes in ihre Gruppen auf; ohne ihn bliebe
    # der Zugriff verwehrt.
    local vorbereitung='
        mknod /dev/kfd c 1 3 && chown 0:4711 /dev/kfd && chmod 660 /dev/kfd
        mkdir -p /dev/dri
        mknod /dev/dri/renderD128 c 1 3 && chown 0:4712 /dev/dri/renderD128 && chmod 660 /dev/dri/renderD128
        mknod /dev/dri/card0 c 1 3 && chown 0:4713 /dev/dri/card0 && chmod 660 /dev/dri/card0'
    docker run --rm --network none --entrypoint sh "$IMAGE" -c "$vorbereitung
        exec infvr-entrypoint sh -c 'id -u; id -G; : </dev/kfd && : >/dev/dri/renderD128 && : </dev/dri/card0 && echo zugriff'" \
        >"$out" 2>"$log" || { cat "$out" >>"$log"; fehler "DIST-013/AK6: kein Zugriff auf die Geräte" 20; }
    [ "$(sed -n 1p "$out")" != 0 ] || fehler "DIST-013/AK6: Dienst liefe als root"
    for gruppe in 4711 4712 4713; do
        sed -n 2p "$out" | tr ' ' '\n' | grep -qx "$gruppe" || fehler "DIST-013/AK6: Gruppe $gruppe nicht übernommen: $(sed -n 2p "$out")"
    done
    grep -qx zugriff "$out" || fehler "DIST-013/AK6: Zugriff nicht bestätigt"
    # Gegenprobe: derselbe Benutzer ohne die Gruppen kommt nicht an die Geräte.
    if docker run --rm --network none --entrypoint sh "$IMAGE" -c "$vorbereitung
        exec setpriv --reuid 1000 --regid 1000 --clear-groups sh -c ': </dev/kfd'" >/dev/null 2>&1; then
        fehler "DIST-013/AK6: Gegenprobe ohne Gruppen hat Zugriff – die Prüfung beweist nichts"
    fi

    # START-005/AK2: Die Systemprüfung im Container sieht die durchgereichten Geräte.
    docker run -d --name "$c-geraete" --network none --entrypoint sh "$IMAGE" -c "$vorbereitung
        chmod 000 /dev/dri/card0
        exec infvr-entrypoint infvr-server" >"$log" 2>&1 || fehler "Container mit Geräten startet nicht"
    warte 40 gesund "$c-geraete" || fehler "Container mit Geräten wird nicht bereit"
    docker exec -u 1000 "$c-geraete" infvr-ctl check >"$out" 2>&1
    grep -q '/dev/kfd: durchgereicht und für den Benutzer des Dienstes zugänglich' "$out" \
        && grep -q '/dev/dri/renderD128: durchgereicht und für den Benutzer des Dienstes zugänglich' "$out" \
        || { cp "$out" "$log"; fehler "START-005/AK2: Systemprüfung sieht die Geräte nicht" 40; }
    docker rm -f "$c-geraete" >/dev/null
}

# Wert aus `docker compose config` als JSON
compose_json() { docker compose -f compose.yaml --profile "$1" config --format json 2>>"$log"; }

pruefe_compose() {
    local profil dienst
    for profil in amd nvidia cpu; do
        # DIST-013/AK5: jedes Profil ist formal gültig, mit unveränderter Datei und ohne Variablen
        env -u INFVR_IMAGE docker compose -f compose.yaml --profile "$profil" config -q >"$log" 2>&1 \
            || fehler "DIST-013/AK5: Profil $profil ist nicht gültig" 20
        dienst=$(env -u INFVR_IMAGE -u INFVR_PORT -u INFVR_MODELL_PORT -u INFVR_DATEN \
            -u INFVR_MODELLE -u INFVR_HF_CACHE docker compose -f compose.yaml --profile "$profil" \
            config --format json | jq -c --arg p "$profil" '.services[$p]')
        [ "$dienst" != null ] || fehler "DIST-013/AK5: Profil $profil startet keinen Dienst"
        # DIST-013/AK3: alle veröffentlichten Ports nur am eigenen Rechner
        jq -e '.ports | length == 2 and all(.host_ip == "127.0.0.1")' >/dev/null <<<"$dienst" \
            || fehler "DIST-013/AK3: Profil $profil veröffentlicht einen Port nicht nur an 127.0.0.1"
        # DIST-013/AK2: Vorgaben, mit denen der Start gelingt
        jq -e '[.ports[].published] == ["8787", "8788"]' >/dev/null <<<"$dienst" \
            || fehler "DIST-013/AK2: Vorgabe-Ports von Profil $profil stimmen nicht"
        jq -e '[.volumes[] | select(.type == "volume") | .target] | sort == ["/daten", "/hf", "/modelle"]' >/dev/null <<<"$dienst" \
            || fehler "DIST-013/AK2: Vorgaben für Daten, Modelle und Cache fehlen in Profil $profil"
        # DIST-013/AK4: Modellordner nur lesend
        jq -e '.volumes[] | select(.target == "/modelle") | .read_only == true' >/dev/null <<<"$dienst" \
            || fehler "DIST-013/AK4: /modelle ist in Profil $profil nicht nur lesend"
    done
    # GPU-Zugriff je Profil, wie in den Anleitungen der Engines belegt; der Nachweis auf
    # Zielhardware steht aus (begründete Lücke in tools/ak-luecken.txt).
    compose_json amd | jq -e '.services.amd
        | ([.devices[] | if type == "object" then .source else split(":")[0] end] | sort == ["/dev/dri", "/dev/kfd"])
        and (.security_opt | index("seccomp=unconfined") != null)' >/dev/null \
        || fehler "Profil amd reicht /dev/kfd und /dev/dri nicht durch"
    compose_json nvidia | jq -e '.services.nvidia.deploy.resources.reservations.devices[0]
        | .driver == "nvidia" and (.capabilities | index("gpu") != null)' >/dev/null \
        || fehler "Profil nvidia fordert keine GPU an"
    compose_json cpu | jq -e '.services.cpu | has("devices") or has("deploy") | not' >/dev/null \
        || fehler "Profil cpu reicht Geräte durch"

    # DIST-013/AK2: jede Variable wirkt; Ordner des Rechners bleiben bei den Modellen nur lesend
    dienst=$(INFVR_PORT=18787 INFVR_MODELL_PORT=18788 INFVR_DATEN=/srv/daten INFVR_MODELLE=/srv/modelle \
        INFVR_HF_CACHE=/srv/hf compose_json cpu | jq -c '.services.cpu')
    jq -e '[.ports[].published] == ["18787", "18788"]
        and ([.volumes[] | select(.type == "bind") | "\(.source):\(.target)"] | sort
             == ["/srv/daten:/daten", "/srv/hf:/hf", "/srv/modelle:/modelle"])
        and (.volumes[] | select(.target == "/modelle") | .read_only == true)
        and (.environment.INFVR_ERLAUBTE_NAMEN | contains("127.0.0.1:18787"))' >/dev/null <<<"$dienst" \
        || { echo "$dienst" >"$log"; fehler "DIST-013/AK2: Variablen wirken nicht" 5; }

    # DIST-013/AK1, AK5: Profil cpu starten, mit unveränderter Datei. Ist der Vorgabe-Port
    # auf dem Rechner belegt (z. B. vom Entwicklungsmodus), mit einem anderen Port.
    local port=8787 modell=8788 versuch hinweis=""
    for versuch in 1 2 3; do
        if INFVR_IMAGE="$IMAGE" INFVR_PORT=$port INFVR_MODELL_PORT=$modell \
            docker compose -p "$lauf" -f compose.yaml --profile cpu up -d --wait --wait-timeout 60 >"$log" 2>&1; then
            break
        fi
        grep -qiE 'port is already allocated|address already in use|Ports are not available' "$log" \
            || fehler "DIST-013/AK1: docker compose --profile cpu up -d scheitert" 30
        docker compose -p "$lauf" -f compose.yaml --profile cpu down -v >/dev/null 2>&1
        [ "$versuch" -lt 3 ] || fehler "DIST-013/AK1: kein freier Port gefunden" 10
        port=$(( 20000 + RANDOM % 20000 ))
        modell=$(( port + 1 ))
        hinweis=" (Vorgabe-Port belegt, geprüft mit Port $port)"
    done
    local id
    id=$(docker compose -p "$lauf" -f compose.yaml --profile cpu ps -q cpu)
    [ -n "$id" ] || fehler "DIST-013/AK1: Dienst cpu läuft nicht"
    # veröffentlicht an 127.0.0.1 des Rechners
    docker port "$id" 8787/tcp >"$out" 2>&1
    grep -qx "127.0.0.1:$port" "$out" || { cp "$out" "$log"; fehler "DIST-013/AK3: Port nicht an 127.0.0.1:$port veröffentlicht" 5; }
    # Oberfläche unter der Adresse, die der Browser verwendet
    docker run --rm --network "container:$id" "$TOOLS_IMAGE" \
        curl -fsS -H "Host: 127.0.0.1:$port" http://127.0.0.1:8787/ >"$out" 2>"$log" \
        && grep -qi '<!doctype html' "$out" || fehler "DIST-013/AK1: Oberfläche nicht erreichbar" 10
    # mit der Compose-Datei gibt es keine Warnung: veröffentlicht wird nur am eigenen Rechner
    docker logs "$id" >"$out" 2>&1
    if grep -q 'WARNUNG' "$out"; then cp "$out" "$log"; fehler "DIST-015/AK3: Warnung trotz Veröffentlichung an 127.0.0.1" 10; fi
    docker compose -p "$lauf" -f compose.yaml --profile cpu down -v >/dev/null 2>&1
    compose_hinweis=$hinweis
}

case "${1:-}" in
    bauen)
        bauen
        echo "OK: Image $IMAGE gebaut"
        ;;
    "")
        bauen
        pruefe_inhalt
        pruefe_layout
        pruefe_start
        pruefe_bezug
        pruefe_geraete
        pruefe_compose
        echo "OK: Image $IMAGE: ${groesse} MB, ohne Engine, nicht als root, bereit ohne Netz und GPU, Desktop-Verzeichnis lesbar, Bezug überlebt den Wechsel des Image, Gerätegruppen übernommen; Compose-Profile gültig, cpu gestartet${compose_hinweis}"
        ;;
    *)
        echo "Aufruf: tools/image.sh [bauen]"
        exit 2
        ;;
esac
