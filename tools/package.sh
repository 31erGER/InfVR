#!/usr/bin/env bash
# Paketbau im Container (DIST-002/AK1) in zwei Läufen, aufgerufen von tools/pakete.sh:
#
#   package.sh build   .deb und AppImage bauen (mit Netz: Abhängigkeiten, AppImage-Werkzeug)
#   package.sh e2e     Ende-zu-Ende-Prüfung der gebauten App unter Xvfb mit Fenstermanager;
#                      läuft in einem Container ohne Netz, damit jede Prüfung zugleich den
#                      Betrieb ohne Netzverbindung nachweist (DIST-005/AK4)
#
# Die Oberfläche (frontend/dist) ist vorher gebaut. Erfolg: knappe Zusammenfassung.
# Fehler: nur die nötige Ausgabe, Exit-Code != 0.
set -uo pipefail
cd "$(dirname "$0")/.."

log=$(mktemp)
fail() {
    echo "FEHLER: $1"
    tail -n "${2:-60}" "$log"
    exit 1
}
release=/work/target/release

build() {
    [ -f frontend/dist/index.html ] || { echo "FEHLER: frontend/dist fehlt (npm run build)"; exit 1; }
    cargo build --release -p infvr-daemon --bin infvr-daemon --quiet >"$log" 2>&1 \
        || fail "Build des Dienstes" 40
    # Simulierte Engine und Testprogramm für den Lauf ohne Netz vorab übersetzen
    cargo build -p mock-engine --quiet >"$log" 2>&1 || fail "Build der simulierten Engine" 40
    # Werkzeug der Prüfung auf frischen Distributionen (tools/fresh-start.sh): gebaut auf
    # der ältesten unterstützten, damit es auf allen läuft
    cargo build -p infvr-daemon --bin infvr-ctl --quiet >"$log" 2>&1 || fail "Build von infvr-ctl" 40
    cargo test -p infvr-app --test e2e --no-run --quiet >"$log" 2>&1 || fail "Build der Ende-zu-Ende-Prüfung" 40

    # Das Dienstprogramm kommt neben die Anwendung (/usr/bin), in beiden Formaten.
    override=$(mktemp --suffix=.json)
    cat >"$override" <<EOF
{"bundle": {"linux": {
  "deb": {"files": {"/usr/bin/infvr-daemon": "$release/infvr-daemon"}},
  "appimage": {"files": {"/usr/bin/infvr-daemon": "$release/infvr-daemon"}}
}}}
EOF
    (cd crates/app-tauri && cargo tauri build --ci --bundles deb,appimage --config "$override") >"$log" 2>&1 \
        || fail "cargo tauri build" 80

    bundle=$release/bundle
    deb=$(ls "$bundle"/deb/*.deb 2>/dev/null | head -n1)
    appimage=$(ls "$bundle"/appimage/*.AppImage 2>/dev/null | head -n1)
    [ -n "$deb" ] && [ -n "$appimage" ] || fail "Pakete fehlen in $bundle" 20
    # Ergebnis auf den Rechner: dist/ im Quellverzeichnis (nicht eingecheckt)
    {
        mkdir -p dist/pruefung && rm -f dist/*.deb dist/*.AppImage && cp "$deb" "$appimage" dist/             && cp /work/target/debug/infvr-ctl /work/target/debug/mock-engine dist/pruefung/
    } >"$log" 2>&1 || fail "Ablage der Pakete in dist/ (Schreibrechte im Quellverzeichnis?)" 10
    printf 'OK: %s (%s), %s (%s)\n' \
        "$(basename "$deb")" "$(du -h "$deb" | cut -f1)" \
        "$(basename "$appimage")" "$(du -h "$appimage" | cut -f1)"
}

e2e() {
    deb=$(ls dist/*.deb 2>/dev/null | head -n1)
    appimage=$(ls dist/*.AppImage 2>/dev/null | head -n1)
    [ -n "$deb" ] && [ -n "$appimage" ] || { echo "FEHLER: Pakete fehlen in dist/"; exit 1; }
    # Bildschirmsitzung mit Fenstermanager für das Schließen wie durch den Benutzer
    export DISPLAY=:99
    Xvfb :99 -screen 0 1440x900x24 -nolisten tcp >/dev/null 2>&1 &
    xvfb=$!
    for _ in $(seq 50); do xdotool getdisplaygeometry >/dev/null 2>&1 && break; sleep 0.1; done
    openbox >/dev/null 2>&1 &
    wm=$!
    sleep 1
    trap 'kill $wm $xvfb 2>/dev/null' EXIT

    INFVR_TEST_DEB="$PWD/$deb" INFVR_TEST_APPIMAGE="$PWD/$appimage" \
        cargo test --offline -p infvr-app --test e2e --quiet -- --ignored --test-threads 1 --nocapture >"$log" 2>&1 \
        || fail "Ende-zu-Ende-Prüfung der App" 80
    grep -Eo '(MESSUNG|PAKET).*' "$log"
    passed=$(grep -Eo '[0-9]+ passed' "$log" | awk '{s+=$1} END {print s+0}')
    echo "OK: Ende-zu-Ende ohne Netz: $passed Tests bestanden"
}

case "${1:-}" in
    build) build ;;
    e2e) e2e ;;
    *) echo "Aufruf: package.sh build|e2e"; exit 2 ;;
esac
