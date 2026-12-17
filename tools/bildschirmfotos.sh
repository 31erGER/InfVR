#!/usr/bin/env bash
# Bildschirmfotos jeder Ansicht und jedes im Browser erreichbaren Dialogs in beiden
# Farbschemata (UI-003 AK5, Spec v1.7 §8) zur Abnahme durch den Auftraggeber.
#
# Aufruf:  tools/bildschirmfotos.sh [<Zielordner im Projekt>] [--bisherig] [--nur-belege]
#          (Vorgabe dist/bildschirmfotos und die neue Oberfläche; --bisherig: die bisherige;
#          --nur-belege: Messungen ohne Fotos)
#          Unter Windows: pwsh tools/bildschirmfotos.ps1
#
# Ablauf: Dienst und Oberfläche des Entwicklungsmodus starten in einem eigenen Projekt mit
# eigenen Daten und ohne veröffentlichten Port; Beispieldaten (simulierte Engine, ein
# Modellordner, zwei Presets, laufender Server mit Ausgabe, simulierte GPU-Werte) kommen
# über die Schnittstelle. Fotografiert wird in WebKitGTK, der Web-Ansicht der Desktop-App
# unter Linux, in drei Breiten. Dabei misst das Skript, was sich am Bild messen lässt:
# Inhalt, der über den rechten Rand ragt; ob die Web-Ansicht das Farbschema meldet und
# Änderungen weitergibt; ob Unschärfe unterstützt wird und was sie bei laufendem Terminal
# kostet; ob die mitgelieferten Schriften geladen sind. Ergebnis in <Ziel>/bericht.txt.
#
# Erfolg: Zahl der Fotos und die Befunde. Fehler: Exit-Code 1 (auch bei überstehendem Inhalt).
set -uo pipefail
. "$(dirname "$0")/lib.sh"
werkzeug "$0" "$@"

ziel=dist/bildschirmfotos
weitere=()
for a in "$@"; do case "$a" in --*) weitere+=("$a") ;; *) ziel=$a ;; esac; done
projekt=infvr-bildschirm
daten=infvr-bildschirm-daten
zusatz=$(mktemp --suffix=.yaml)
# Kein Port auf dem Rechner: Ein laufender Entwicklungsmodus bleibt unberührt.
cat >"$zusatz" <<'EOF'
services:
  dienst:
    ports: !reset []
  oberflaeche:
    ports: !reset []
EOF
compose() {
    INFVR_SRC="$SRC" INFVR_BESITZER="$BESITZER" INFVR_DEV_PORT=5173 INFVR_DEV_DATEN="$daten" INFVR_DEV_ABFRAGEN="" \
        docker compose -p "$projekt" -f container/dev.compose.yaml -f "$zusatz" "$@"
}
trap 'compose down >/dev/null 2>&1; docker volume rm -f "$daten" >/dev/null 2>&1' EXIT

baue_stufe1
docker build --quiet -t infvr-bildschirm -f container/bildschirm.Dockerfile container >"$log" 2>&1 \
    || fehler "Umgebung für die Bildschirmfotos ließ sich nicht bauen" 30
for v in infvr-target infvr-cargo infvr-node-modules "$daten"; do docker volume create "$v" >/dev/null; done
docker run --rm -v "$daten:/d" -v infvr-node-modules:/nm "$NODE_IMAGE" \
    sh -c "chown 1000:1000 /d && chown $BESITZER /nm" >"$log" 2>&1 || fehler "Volumes vorbereiten" 10
echo "Dienst und Oberfläche starten (beim ersten Mal baut der Dienst einige Minuten) …"
compose up -d --wait --wait-timeout 1200 >"$log" 2>&1 \
    || { compose logs --tail 40 >>"$log" 2>&1; fehler "Dienst und Oberfläche starten nicht" 60; }
ui=$(compose ps -q oberflaeche)
dienst=$(compose ps -q dienst)

# Beispielmodell: ein Hugging-Face-Ordner mit Konfiguration und dünn belegten Gewichten
docker exec -u 1000 "$dienst" sh -c '
    d=/home/infvr/.local/modelle/Qwen3-8B && mkdir -p "$d" && cd "$d" &&
    cat > config.json <<JSON
{"architectures": ["Qwen3ForCausalLM"], "model_type": "qwen3", "hidden_size": 4096,
 "num_hidden_layers": 36, "num_attention_heads": 32, "num_key_value_heads": 8, "head_dim": 128,
 "intermediate_size": 12288, "max_position_embeddings": 40960, "vocab_size": 151936,
 "torch_dtype": "bfloat16"}
JSON
    truncate -s 8G model-00001-of-00002.safetensors && truncate -s 8G model-00002-of-00002.safetensors' \
    >"$log" 2>&1 || fehler "Beispielmodell anlegen" 10

mkdir -p "$ziel" && uebergib "$ziel"
docker run --rm --init --network "container:$ui" --user "$BESITZER" \
    -e HOME=/tmp -e XDG_RUNTIME_DIR=/tmp -e NO_AT_BRIDGE=1 -e LANG=de_DE.UTF-8 -e LANGUAGE=de -e PYTHONDONTWRITEBYTECODE=1 \
    -v "$SRC:/work/src" -w /work/src infvr-bildschirm \
    xvfb-run -a -s '-screen 0 1600x1200x24' python3 tools/bildschirmfotos.py "$ziel" "${weitere[@]}"
