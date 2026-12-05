#!/usr/bin/env bash
# Paketbau im Container (DIST-002/AK1): .deb und AppImage der Anwendungshülle, danach die
# Ende-zu-Ende-Prüfung der gebauten App unter Xvfb mit Fenstermanager.
# Aufruf über tools/package.ps1; die Oberfläche (frontend/dist) ist dann bereits gebaut.
# Erfolg: knappe Zusammenfassung. Fehler: nur die nötige Ausgabe, Exit-Code != 0.
set -uo pipefail
cd "$(dirname "$0")/.."

log=$(mktemp)
fail() {
    echo "FEHLER: $1"
    tail -n "${2:-60}" "$log"
    exit 1
}

[ -f frontend/dist/index.html ] || { echo "FEHLER: frontend/dist fehlt (npm run build)"; exit 1; }

release=/work/target/release
cargo build --release -p deck-daemon --bin vllm-deck-daemon --quiet >"$log" 2>&1 \
    || fail "Build des Dienstes" 40
# Simulierte Engine für die Ende-zu-Ende-Prüfung
cargo build -p mock-engine --quiet >"$log" 2>&1 || fail "Build der simulierten Engine" 40

# Das Dienstprogramm kommt neben die Anwendung (/usr/bin), in beiden Formaten.
override=$(mktemp --suffix=.json)
cat >"$override" <<EOF
{"bundle": {"linux": {
  "deb": {"files": {"/usr/bin/vllm-deck-daemon": "$release/vllm-deck-daemon"}},
  "appimage": {"files": {"/usr/bin/vllm-deck-daemon": "$release/vllm-deck-daemon"}}
}}}
EOF
(cd crates/app-tauri && cargo tauri build --ci --bundles deb,appimage --config "$override") >"$log" 2>&1 \
    || fail "cargo tauri build" 80

bundle=$release/bundle
deb=$(ls "$bundle"/deb/*.deb 2>/dev/null | head -n1)
appimage=$(ls "$bundle"/appimage/*.AppImage 2>/dev/null | head -n1)
[ -n "$deb" ] && [ -n "$appimage" ] || fail "Pakete fehlen in $bundle" 20

# Ergebnis auf den Rechner: dist/ im Quellverzeichnis (nicht eingecheckt)
mkdir -p dist
cp "$deb" "$appimage" dist/

# Bildschirmsitzung mit Fenstermanager für das Schließen wie durch den Benutzer
export DISPLAY=:99
Xvfb :99 -screen 0 1440x900x24 -nolisten tcp >/dev/null 2>&1 &
xvfb=$!
for _ in $(seq 50); do xdotool getdisplaygeometry >/dev/null 2>&1 && break; sleep 0.1; done
openbox >/dev/null 2>&1 &
wm=$!
sleep 1
trap 'kill $wm $xvfb 2>/dev/null' EXIT

VLLM_DECK_TEST_DEB="$deb" VLLM_DECK_TEST_APPIMAGE="$appimage" \
    cargo test -p deck-app --test e2e --quiet -- --ignored --test-threads 1 --nocapture >"$log" 2>&1 \
    || fail "Ende-zu-Ende-Prüfung der App" 80
grep -Eo '(MESSUNG|PAKET).*' "$log"
passed=$(grep -Eo '[0-9]+ passed' "$log" | awk '{s+=$1} END {print s+0}')
printf 'OK: %s (%s), %s (%s); Ende-zu-Ende: %s Tests bestanden\n' \
    "$(basename "$deb")" "$(du -h "$deb" | cut -f1)" \
    "$(basename "$appimage")" "$(du -h "$appimage" | cut -f1)" "$passed"
