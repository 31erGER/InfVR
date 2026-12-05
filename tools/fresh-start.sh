#!/usr/bin/env bash
# Start auf einer frischen Installation (DIST-002/AK2) – läuft als root in einem
# unveränderten Basis-Image (debian:trixie, ubuntu:24.04), aufgerufen von tools/package.ps1.
#  1. AppImage ohne installierte Web-Ansicht (es bringt alles mit)
#  2. .deb über die Paketverwaltung: Abhängigkeiten lösen sich auf, Menüeintrag vorhanden,
#     Start bis zur geladenen Oberfläche, danach wieder entfernbar (DIST-001/AK1)
# Erfolg: eine Zeile. Fehler: nur die nötige Ausgabe, Exit-Code != 0.
set -uo pipefail
cd "$(dirname "$0")/.."
. /etc/os-release
distro="$PRETTY_NAME"
fail() {
    echo "FEHLER ($distro): $1"
    [ -f /tmp/app.log ] && tail -n 30 /tmp/app.log
    ps -eo pid,ppid,etime,comm | tail -n 12
    exit 1
}

export DEBIAN_FRONTEND=noninteractive
apt-get update -qq >/dev/null 2>&1 || fail "apt-get update"
apt-get install -y -qq --no-install-recommends xvfb xauth procps >/dev/null 2>&1 || fail "Xvfb installieren"
# Grundausstattung jeder Desktop-Installation: GTK 3 und die Grafikschicht (Mesa), die
# AppImages grundsätzlich vom System nehmen, weil sie zum Grafiktreiber gehört. Die
# Web-Ansicht (WebKitGTK) ist bewusst nicht installiert – das AppImage muss sie
# mitbringen, das .deb zieht sie über die Paketverwaltung nach.
apt-get install -y -qq --no-install-recommends libgtk-3-0t64 libgl1 libegl1 libgbm1 libdrm2 \
    libx11-xcb1 libgpg-error0 >/dev/null 2>&1 || fail "Desktop-Grundausstattung installieren"
if dpkg -l 'libwebkit2gtk-4.1-0*' 2>/dev/null | grep -q '^ii'; then fail "WebKitGTK schon vorhanden"; fi
useradd --create-home tester 2>/dev/null

deb=$(ls dist/vllm-deck_*_amd64.deb | head -n1)
appimage=$(ls dist/vllm-deck_*_amd64.AppImage | head -n1)
cp "$appimage" /tmp/vllm-deck.AppImage && chmod 755 /tmp/vllm-deck.AppImage

# Startet ein Programm als gewöhnlicher Benutzer unter Xvfb und wartet, bis die Oberfläche
# geladen ist und der Dienst seinen Socket geöffnet hat.
start_as_user() {
    rm -f /tmp/app.log
    runuser -u tester -- env APPIMAGE_EXTRACT_AND_RUN=1 bash -c '
        export XDG_RUNTIME_DIR=$(mktemp -d)
        # beide Ausgaben: xvfb-run von Ubuntu leitet die Fehlerausgabe auf stdout um
        setsid xvfb-run -a '"$1"' >/tmp/app.log 2>&1 &
        group=$!
        for _ in $(seq 600); do grep -q "Oberfläche geladen" /tmp/app.log && break; sleep 0.1; done
        ok=1
        grep -q "Oberfläche geladen" /tmp/app.log || { echo "Oberfläche nicht geladen" >>/tmp/app.log; ok=0; }
        test -S "$XDG_RUNTIME_DIR/vllm-deck/daemon.sock" || { echo "kein Dienst-Socket" >>/tmp/app.log; ok=0; }
        kill -TERM -- -"$group" 2>/dev/null; sleep 1
        [ "$ok" = 1 ]'
}

start_as_user /tmp/vllm-deck.AppImage || fail "AppImage startet nicht"
appimage_ok="AppImage"

apt-get install -y -qq --no-install-recommends "./$deb" >/tmp/apt.log 2>&1 || { cat /tmp/apt.log | tail -20; fail ".deb installieren"; }
[ -f /usr/share/applications/vllm-deck.desktop ] || fail "Menüeintrag fehlt"
start_as_user vllm-deck || fail ".deb startet nicht"
apt-get remove -y -qq vllm-deck >/dev/null 2>&1 || fail ".deb entfernen"
[ ! -e /usr/bin/vllm-deck ] && [ ! -e /usr/bin/vllm-deck-daemon ] || fail "nach dem Entfernen bleiben Programme zurück"

echo "OK: $distro: $appimage_ok und .deb starten frisch installiert, .deb wieder entfernbar"
