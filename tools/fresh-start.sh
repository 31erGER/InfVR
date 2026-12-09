#!/usr/bin/env bash
# Die Installationswege AppImage und .deb auf einer frischen Installation (DIST-002/AK2,
# DIST-009, DIST-010, START-002) – läuft als root in einem unveränderten Basis-Image
# (debian:trixie, ubuntu:24.04), aufgerufen von tools/pakete.sh.
#
# Installiert und gestartet wird mit den Befehlen des Schnellstarts, wörtlich aus der README
# gelesen (tools/schnellstart.sh); die Dateien kommen aus dist/release statt aus dem Netz.
#  A. AppImage ohne installierte Web-Ansicht: Schnellstart, Start ohne FUSE, Austausch der
#     Datei gegen eine neuere bei laufendem Dienst – die Daten bleiben
#  B. .deb über die Paketverwaltung: Schnellstart, Menüeintrag, Aktualisierung bei
#     laufendem Dienst – die Daten bleiben –, Entfernen lässt die Daten des Benutzers
# Die Daten (Einstellung, Katalogeintrag, Preset, bezogene Engine) entstehen über die
# Anwendung selbst; dist/pruefung enthält dafür infvr-ctl und die simulierte Engine.
# Erfolg: eine Zeile. Fehler: nur die nötige Ausgabe, Exit-Code != 0.
set -uo pipefail
cd "$(dirname "$0")/.."
src=$PWD
. /etc/os-release
distro="$PRETTY_NAME"
# Protokolle nicht in /tmp: Dort verweigert der Kernel (fs.protected_regular) root das
# Öffnen einer Datei, die dem Testbenutzer gehört, und genau so hängt `starte` die Ausgabe
# der Anwendung an.
protokolle=/var/log/infvr-pruefung
mkdir -p "$protokolle"
fail() {
    echo "FEHLER ($distro): $1"
    [ -f $protokolle/schritt.log ] && tail -n 25 $protokolle/schritt.log
    [ -f $protokolle/app.log ] && tail -n 20 $protokolle/app.log
    ps -eo pid,ppid,user,etime,comm | tail -n 12
    exit 1
}

release=$src/dist/release
werkzeug=$src/dist/pruefung
for datei in "$release/infvr_amd64.deb" "$release/InfVR-x86_64.AppImage" "$werkzeug/infvr-ctl" "$werkzeug/mock-engine"; do
    [ -f "$datei" ] || { echo "FEHLER: $datei fehlt (tools/pakete.sh baut es)"; exit 1; }
done

# --- Frische Umgebung ----------------------------------------------------------------
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq >/dev/null 2>&1 || fail "apt-get update"
# Werkzeuge der Prüfung und die Voraussetzungen, die der Schnellstart nennt (curl, sudo)
apt-get install -y -qq --no-install-recommends xvfb xauth procps jq curl ca-certificates sudo \
    >$protokolle/schritt.log 2>&1 || fail "Werkzeuge der Prüfung installieren"
# Grundausstattung jeder Desktop-Installation: GTK 3 und die Grafikschicht (Mesa), die
# AppImages grundsätzlich vom System nehmen, weil sie zum Grafiktreiber gehört. Die
# Web-Ansicht (WebKitGTK) ist bewusst nicht installiert – das AppImage muss sie
# mitbringen, das .deb zieht sie über die Paketverwaltung nach.
apt-get install -y -qq --no-install-recommends libgtk-3-0t64 libgl1 libegl1 libgbm1 libdrm2 \
    libx11-xcb1 libgpg-error0 >$protokolle/schritt.log 2>&1 || fail "Desktop-Grundausstattung installieren"
if dpkg -l 'libwebkit2gtk-4.1-0*' 2>/dev/null | grep -q '^ii'; then fail "WebKitGTK schon vorhanden"; fi

# Der Anwender: gewöhnlicher Benutzer mit sudo, einer Bildschirmsitzung und einem
# Laufzeitverzeichnis, wie sie eine Desktop-Anmeldung bereitstellt.
useradd --create-home tester 2>/dev/null
echo 'tester ALL=(ALL) NOPASSWD:ALL' >/etc/sudoers.d/tester
# apt fragt vor der Installation zurück; die Prüfung bestätigt wie der Anwender.
echo 'APT::Get::Assume-Yes "true";' >/etc/apt/apt.conf.d/90-pruefung
lauf=/tmp/lauf-tester
install -d -m 700 -o tester -g tester "$lauf"
export DISPLAY=:99
Xvfb :99 -screen 0 1440x900x24 -nolisten tcp >/dev/null 2>&1 &
for _ in $(seq 50); do [ -e /tmp/.X11-unix/X99 ] && break; sleep 0.1; done
[ -e /tmp/.X11-unix/X99 ] || fail "Xvfb startet nicht"
# In Containern fehlt FUSE; das AppImage entpackt sich dann selbst (DIST-010/AK2 prüft
# den Schalter dafür eigens).
umgebung=(HOME=/home/tester XDG_RUNTIME_DIR="$lauf" DISPLAY=:99 APPIMAGE_EXTRACT_AND_RUN=1)

# als_anwender <Ordner> <Befehl>: führt einen Befehl so aus, wie ihn der Anwender eintippt
als_anwender() {
    runuser -u tester -- env "${umgebung[@]}" bash -c "mkdir -p '$1' && cd '$1' && $2"
}

# starte <Ordner> <Befehl>: startet die Anwendung und wartet, bis die Oberfläche geladen
# ist und der Dienst seinen Kanal geöffnet hat
starte() {
    rm -f $protokolle/app.log
    : >$protokolle/app.log
    chown tester $protokolle/app.log
    runuser -u tester -- env "${umgebung[@]}" setsid bash -c "cd '$1' && exec $2" >>$protokolle/app.log 2>&1 &
    for _ in $(seq 600); do grep -q "Oberfläche geladen" $protokolle/app.log && break; sleep 0.1; done
    grep -q "Oberfläche geladen" $protokolle/app.log || { echo "Oberfläche nicht geladen" >>$protokolle/app.log; return 1; }
    [ -S "$lauf/infvr/daemon.sock" ] || { echo "kein Dienst-Socket" >>$protokolle/app.log; return 1; }
}

# Beendet die Oberfläche; der Dienst läuft weiter, solange ein Server läuft (PROC-013).
beende_oberflaeche() {
    pkill -TERM -u tester -x infvr 2>/dev/null
    for _ in $(seq 100); do pgrep -u tester -x infvr >/dev/null || return 0; sleep 0.1; done
    pkill -KILL -u tester -x infvr 2>/dev/null
}

# ruf <Methode> [<JSON>]: Aufruf der Anwendungslogik des laufenden Dienstes, Ergebnis als JSON
ruf() {
    printf '%s' "${2:-null}" | runuser -u tester -- env "${umgebung[@]}" INFVR_DAEMON="$dienst" \
        "$werkzeug/infvr-ctl" call "$1" - 2>>$protokolle/schritt.log
}

# warte <Sekunden> <Befehl…>
warte() {
    local bis=$(( $(date +%s) + $1 ))
    shift
    until "$@" >/dev/null 2>&1; do
        [ "$(date +%s)" -lt "$bis" ] || return 1
        sleep 0.2
    done
}

modell=/home/tester/modelle/pruefmodell
preset_id=0b0e3c52-55f7-4f3e-8a55-3d1e5a7c9e12

# Legt über die Anwendung an: Einstellung, Katalogeintrag, bezogene Engine, Preset – und
# startet einen Server, damit der Dienst die Aktualisierung überdauert.
daten_anlegen() {
    : >$protokolle/schritt.log
    als_anwender "$modell" 'printf "%s" "{\"architectures\": [\"Qwen3ForCausalLM\"], \"hidden_size\": 64, \"num_hidden_layers\": 2, \"num_attention_heads\": 4, \"vocab_size\": 100, \"max_position_embeddings\": 32768, \"torch_dtype\": \"bfloat16\"}" >config.json && head -c 100 /dev/zero >model.safetensors' \
        || return 1
    ruf settings.set '{"key": "ring_lines", "value": 4321}' >/dev/null || return 1
    ruf catalog.add "{\"path\": \"$modell\"}" >/dev/null || return 1
    local rezept
    rezept=$(printf '%s\n' 'format = 1' 'engine = "mock"' 'title = "Simulierte Engine"' '' \
        '[[variants]]' 'id = "lokal"' 'title = "Lokal"' 'source = "lokal (Prüfung)"' \
        'program = "{dir}/bin/mock-engine"' '' \
        '[[variants.steps]]' 'title = "Verzeichnis anlegen"' 'run = ["mkdir", "-p", "{dir}/bin"]' '' \
        '[[variants.steps]]' 'title = "Programm kopieren"' \
        "run = [\"cp\", \"$werkzeug/mock-engine\", \"{dir}/bin/mock-engine\"]")
    ruf recipes.save "$(jq -cn --arg t "$rezept" '{kind: "mock", text: $t}')" >/dev/null || return 1
    ruf engines.install '{"kind": "mock", "variant": "lokal"}' >/dev/null || return 1
    bezogen() { [ "$(ruf status | jq -r '.job.state.state')" = succeeded ]; }
    warte 30 bezogen || { ruf status >>$protokolle/schritt.log; return 1; }
    engine=$(ruf engines.list | jq -r '.[0].id')
    preset=$(jq -cn --arg id "$preset_id" --arg e "$engine" --arg m "$modell" '{preset: {id: $id, name: "Prüfpreset",
        engine_id: $e, schema_version_snapshot: "", updated_at: "",
        settings: {model_ref: $m, values: {"--port": 18000, "--host": "127.0.0.1"}, env: {}, raw_extra: [], secret_env: {}}}}')
    ruf presets.save "$preset" >/dev/null || return 1
    server_starten
}

server_starten() {
    ruf server.start "$preset" >/dev/null || return 1
    bereit() { [ "$(ruf status | jq -r '.state.state')" = ready ]; }
    warte 30 bereit || { ruf status >>$protokolle/schritt.log; return 1; }
}

# Presets, Katalog, Einstellungen und bezogene Engine sind da; mit „laeuft“ außerdem:
# derselbe Dienst mit demselben Server wie zuvor.
daten_pruefen() {
    : >$protokolle/schritt.log
    [ "$(ruf settings.get | jq -r '.settings.ring_lines')" = 4321 ] || { echo "Einstellung fehlt" >>$protokolle/schritt.log; return 1; }
    ruf presets.list | jq -e '[.groups[].presets[].name] | index("Prüfpreset") != null' >/dev/null \
        || { echo "Preset fehlt" >>$protokolle/schritt.log; return 1; }
    gelesen() { ruf catalog.list | jq -e '.scan.running == false'; }
    warte 20 gelesen
    ruf catalog.list | jq -e '[.items[].name] | index("pruefmodell") != null' >/dev/null \
        || { echo "Katalogeintrag fehlt" >>$protokolle/schritt.log; return 1; }
    ruf engines.list | jq -e --arg e "$engine" '.[0].id == $e and (.[0].program | startswith("/home/tester/.local/share/infvr/engines/"))' >/dev/null \
        || { echo "bezogene Engine fehlt" >>$protokolle/schritt.log; return 1; }
    [ -x "$(ruf engines.list | jq -r '.[0].program')" ] || { echo "Programm der Engine fehlt" >>$protokolle/schritt.log; return 1; }
    if [ "${1:-}" = laeuft ]; then
        ruf status | jq -e --argjson p "$server_pid" '.state.state == "ready" and .state.pid == $p' >/dev/null \
            || { echo "der Server läuft nicht mehr" >>$protokolle/schritt.log; ruf status >>$protokolle/schritt.log; return 1; }
    fi
}

export INFVR_DOWNLOAD="file://$release"

# === A. AppImage =====================================================================
# START-002/AK1, DIST-010/AK1: Schnellstart wörtlich aus der README – laden, ausführbar
# machen, starten; weitere Schritte sind nicht nötig.
mapfile -t befehle < <(bash tools/schnellstart.sh befehle appimage)
[ "${#befehle[@]}" -ge 2 ] || fail "keine Befehle für das AppImage in der README"
ordner=/home/tester/Downloads
letzter=$(( ${#befehle[@]} - 1 ))
for i in "${!befehle[@]}"; do
    if [ "$i" -lt "$letzter" ]; then
        als_anwender "$ordner" "${befehle[$i]}" >$protokolle/schritt.log 2>&1 || fail "START-002/AK2: Befehl der README scheitert: ${befehle[$i]}"
    else
        starte "$ordner" "${befehle[$i]}" || fail "START-002/AK2, DIST-010/AK1: AppImage startet nicht mit: ${befehle[$i]}"
    fi
done
appimage=$ordner/InfVR-x86_64.AppImage
[ -x "$appimage" ] || fail "nach dem Schnellstart liegt $appimage nicht vor"
beende_oberflaeche

# DIST-010/AK2: Ohne FUSE startet die Anwendung mit --appimage-extract-and-run (hier ohne
# die Variable, die dasselbe bewirkt).
umgebung_mit=("${umgebung[@]}")
umgebung=(HOME=/home/tester XDG_RUNTIME_DIR="$lauf" DISPLAY=:99)
starte "$ordner" "./InfVR-x86_64.AppImage --appimage-extract-and-run" || fail "DIST-010/AK2: Start mit --appimage-extract-and-run scheitert"
umgebung=("${umgebung_mit[@]}")

# DIST-010/AK4: Ohne die Wahl des Benutzers schreibt die Anwendung nichts außerhalb ihrer
# eigenen Verzeichnisse.
fremd=$(find /home/tester -xdev -type f \
    ! -path '/home/tester/Downloads/*' ! -path '/home/tester/.config/infvr/*' \
    ! -path '/home/tester/.local/share/infvr/*' ! -path '/home/tester/.cache/infvr/*' \
    ! -path '/home/tester/.local/state/infvr/*' \
    ! -name '.bash*' ! -name '.profile' ! -name '.sudo_as_admin_successful' \
    ! -path '/home/tester/.cache/*' ! -path '/home/tester/.local/share/org.infvr.desktop/*' \
    ! -path '/home/tester/.local/share/recently-used.xbel' 2>/dev/null)
[ -z "$fremd" ] || { echo "$fremd" >$protokolle/schritt.log; fail "DIST-010/AK4: Dateien außerhalb der eigenen Verzeichnisse"; }
[ ! -e /home/tester/.local/share/applications ] || fail "DIST-010/AK4: Menüeintrag ohne Wahl des Benutzers"

# DIST-010/AK3: Daten über die Anwendung anlegen, die Datei durch eine neuere ersetzen –
# Presets, Katalog, Einstellungen und bezogene Engine bleiben; der Dienst läuft weiter.
dienst=$(ls /home/tester/.local/share/infvr/bin/infvr-daemon-* 2>/dev/null | head -n1)
[ -x "$dienst" ] || fail "Dienstprogramm des AppImage fehlt im Datenverzeichnis"
daten_anlegen || fail "Daten über die Anwendung anlegen"
server_pid=$(ruf status | jq -r '.state.pid')
beende_oberflaeche
als_anwender "$ordner" "rm InfVR-x86_64.AppImage && cp '$release/InfVR-x86_64.AppImage' . && chmod +x InfVR-x86_64.AppImage" \
    >$protokolle/schritt.log 2>&1 || fail "AppImage ersetzen"
starte "$ordner" "./InfVR-x86_64.AppImage" || fail "DIST-010/AK3: ersetztes AppImage startet nicht"
daten_pruefen laeuft || fail "DIST-010/AK3: nach dem Ersetzen des AppImage fehlen Daten"
beende_oberflaeche

# === B. .deb =========================================================================
# START-002/AK1, DIST-009/AK1: Schnellstart wörtlich aus der README; die Abhängigkeiten
# löst die Paketverwaltung auf.
mapfile -t befehle < <(bash tools/schnellstart.sh befehle deb)
[ "${#befehle[@]}" -ge 2 ] || fail "keine Befehle für das .deb in der README"
for befehl in "${befehle[@]}"; do
    als_anwender "$ordner" "$befehl" >$protokolle/schritt.log 2>&1 || fail "START-002/AK2: Befehl der README scheitert: $befehl"
done
[ -x /usr/bin/infvr ] && [ -x /usr/bin/infvr-daemon ] || fail "DIST-009/AK1: Programme fehlen nach der Installation"
# … startet als `infvr` (der Satz nach den Befehlen) …
starte /home/tester infvr || fail "DIST-009/AK1: infvr startet nicht"
# DIST-016/AK1: Derselbe Benutzer findet seine Daten auf dem anderen Installationsweg vor.
daten_pruefen laeuft || fail "DIST-016/AK1: Daten des AppImage-Wegs fehlen nach dem Wechsel zum .deb"
beende_oberflaeche
# … und aus dem Anwendungsmenü: Der Eintrag ist da, sein Befehl startet die Anwendung.
eintrag=/usr/share/applications/infvr.desktop
[ -f "$eintrag" ] || fail "DIST-009/AK1: Menüeintrag fehlt"
menue=$(sed -n 's/^Exec=//p' "$eintrag" | head -n1 | sed 's/ %[a-zA-Z]//g')
[ -n "$menue" ] || fail "DIST-009/AK1: Menüeintrag ohne Befehl"
starte /home/tester "$menue" || fail "DIST-009/AK1: Start aus dem Anwendungsmenü ($menue) scheitert"
beende_oberflaeche

# DIST-009/AK2: Eine neuere Version wird darüber installiert, während Dienst und Server der
# alten laufen. Das neuere Paket ist dasselbe mit höherer Versionsnummer.
neuer=$(mktemp -d)
dpkg-deb -R "$release/infvr_amd64.deb" "$neuer/paket" >$protokolle/schritt.log 2>&1 || fail "Paket auspacken"
sed -i 's/^Version: .*/Version: 99.0.0/' "$neuer/paket/DEBIAN/control"
dpkg-deb -b "$neuer/paket" "$neuer/infvr_amd64.deb" >$protokolle/schritt.log 2>&1 || fail "Paket mit höherer Version bauen"
chmod -R a+rX "$neuer"
als_anwender "$neuer" "sudo apt install ./infvr_amd64.deb" >$protokolle/schritt.log 2>&1 || fail "DIST-009/AK2: Aktualisierung scheitert"
[ "$(dpkg-query -W -f='${Version}' infvr)" = 99.0.0 ] || fail "DIST-009/AK2: nach der Aktualisierung ist nicht die neue Version installiert"
starte /home/tester infvr || fail "DIST-009/AK2: nach der Aktualisierung startet infvr nicht"
daten_pruefen laeuft || fail "DIST-009/AK2: nach der Aktualisierung fehlen Daten"
# Auch ein frisch gestarteter Dienst des Pakets arbeitet mit diesen Daten.
ruf stop >/dev/null || fail "Server stoppen"
beende_oberflaeche
pkill -TERM -u tester -f 'infvr-daemon' 2>/dev/null
warte 20 bash -c '! pgrep -u tester -f infvr-daemon' || fail "der bisherige Dienst endet nicht"
dienst=/usr/bin/infvr-daemon
starte /home/tester infvr || fail "DIST-009/AK2: infvr startet nicht mit dem Dienst des Pakets"
# (gelesen als der Benutzer selbst: Fremde Prozesse darf auch root im Container nicht einsehen)
laufend=$(runuser -u tester -- readlink "/proc/$(pgrep -u tester -x infvr-daemon | head -n1)/exe" 2>$protokolle/schritt.log)
[ "$laufend" = /usr/bin/infvr-daemon ] || fail "der Dienst läuft nicht aus dem Paket, sondern aus: ${laufend:-unbekannt}"
daten_pruefen || fail "DIST-009/AK2: der Dienst des Pakets findet die Daten nicht"
server_starten || fail "DIST-009/AK2: die bezogene Engine startet nach der Aktualisierung nicht"
ruf stop >/dev/null || fail "Server stoppen"
beende_oberflaeche
pkill -TERM -u tester -f 'infvr-daemon' 2>/dev/null
warte 20 bash -c '! pgrep -u tester -f infvr-daemon' || fail "der Dienst endet nicht"

# DIST-009/AK3: Entfernen nimmt die Programme und lässt die Daten des Benutzers.
liste() { find /home/tester/.config/infvr /home/tester/.local/share/infvr -type f -exec sha256sum {} + | sort -k2; }
liste >/tmp/vorher
als_anwender /home/tester "sudo apt remove infvr" >$protokolle/schritt.log 2>&1 || fail "DIST-009/AK3: Entfernen scheitert"
[ ! -e /usr/bin/infvr ] && [ ! -e /usr/bin/infvr-daemon ] && [ ! -e "$eintrag" ] || fail "DIST-009/AK3: nach dem Entfernen bleiben Programme zurück"
liste >/tmp/nachher
[ -s /tmp/vorher ] && cmp -s /tmp/vorher /tmp/nachher || { diff /tmp/vorher /tmp/nachher >$protokolle/schritt.log; fail "DIST-009/AK3: Entfernen hat Daten des Benutzers verändert"; }
grep -q "presets" /tmp/nachher || fail "DIST-009/AK3: Presets fehlen nach dem Entfernen"

echo "OK: $distro: Schnellstart AppImage und .deb aus der README; Start ohne FUSE, Menüeintrag, Austausch, Aktualisierung bei laufendem Dienst und Entfernen lassen die Daten"
