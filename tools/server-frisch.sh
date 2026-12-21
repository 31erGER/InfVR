#!/usr/bin/env bash
# Der Server-Modus als eigenständiges Programm auf einer frischen Installation (DIST-019,
# START-002) – läuft als root in einem unveränderten Basis-Image (debian:trixie,
# ubuntu:24.04), aufgerufen von tools/server-archiv.sh.
#
#  AK2  Das Programm startet im unveränderten Basis-Image, bevor irgendein Paket hinzukommt;
#       es braucht nur Bibliotheken, die das Basis-Image mitbringt.
#  AK1  Schnellstart wörtlich aus der README als gewöhnlicher Benutzer: Die Ausgabe nennt die
#       Adresse an 127.0.0.1, Oberfläche und Schnittstelle antworten, infvr-ctl erreicht ihn.
#  AK5  Ein zweiter Start startet keine zweite Instanz und nennt die Adresse der laufenden.
#  AK3  Benutzerdienst einrichten und entfernen ohne Administratorrechte (systemctl ist im
#       Container ein Ersatz, der die Aufrufe festhält).
#  DIST-019/AK6: Der Weg steht in der Installationsanleitung, und die Prüfung der Dokumentation
#       (START-002) führt seinen Schnellstart hier wörtlich aus.
# Erfolg: eine Zeile. Fehler: nur die nötige Ausgabe, Exit-Code != 0.
set -uo pipefail
cd "$(dirname "$0")/.."
src=$PWD
. /etc/os-release
distro="$PRETTY_NAME"
pruefung=/var/log/infvr-pruefung
mkdir -p "$pruefung"
fail() {
    echo "FEHLER ($distro): $1"
    for datei in "$pruefung"/*.log; do
        [ -s "$datei" ] && { echo "--- $datei"; tail -n 20 "$datei"; }
    done
    exit 1
}

version=$(bash "$src/tools/release.sh" version)
archiv="$src/dist/infvr-server-${version}-x86_64-linux.tar.gz"
[ -f "$archiv" ] && [ -f "$src/dist/server-pruefung/infvr-server-x86_64-linux.tar.gz" ] \
    || fail "Archiv für Version $version fehlt (tools/server-archiv.sh bauen)"

# --- AK2: unverändertes Basis-Image ---------------------------------------------------
vorab=$(mktemp -d)
tar -C "$vorab" -xzf "$archiv" || fail "Archiv lässt sich nicht entpacken"
"$vorab/infvr-server/infvr-server" --version >"$pruefung/vorab.log" 2>&1 \
    || fail "DIST-019/AK2: infvr-server startet im unveränderten Basis-Image nicht"
"$vorab/infvr-server/infvr-ctl" --version >>"$pruefung/vorab.log" 2>&1 \
    || fail "DIST-019/AK2: infvr-ctl startet im unveränderten Basis-Image nicht"
for programm in infvr-server infvr-ctl; do
    ldd "$vorab/infvr-server/$programm" >"$pruefung/ldd.log" 2>&1
    grep -q 'not found' "$pruefung/ldd.log" && fail "DIST-019/AK2: $programm vermisst eine Bibliothek"
done
bibliotheken=$(awk '/=>/ { print $1 }' "$pruefung/ldd.log" | sed 's/\.so.*//' | sort -u | paste -sd' ' -)

# --- Werkzeuge der Prüfung und Voraussetzung des Schnellstarts (curl) -----------------
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq >"$pruefung/apt.log" 2>&1 || fail "apt-get update"
apt-get install -y -qq --no-install-recommends curl ca-certificates procps >"$pruefung/apt.log" 2>&1 \
    || fail "Werkzeuge der Prüfung installieren"

# Der Anwender: gewöhnlicher Benutzer ohne Administratorrechte, mit Laufzeitverzeichnis
useradd --create-home tester 2>/dev/null
lauf=/run/user/$(id -u tester)
install -d -m 700 -o tester -g tester "$lauf"
als() { runuser -u tester -- env HOME=/home/tester XDG_RUNTIME_DIR="$lauf" PATH="/home/tester/bin:/usr/bin:/bin" bash -c "cd /home/tester/probe && $1"; }
install -d -o tester -g tester /home/tester/probe

# --- AK1: Schnellstart aus der README -------------------------------------------------
export INFVR_DOWNLOAD="file://$src/dist/server-pruefung"
mapfile -t befehle < <(bash tools/schnellstart.sh befehle server)
[ "${#befehle[@]}" -ge 2 ] || fail "keine Befehle für den Weg „Eigenständiges Programm“ in der README"
letzter=$(( ${#befehle[@]} - 1 ))
for i in $(seq 0 $(( letzter - 1 ))); do
    als "${befehle[$i]}" >"$pruefung/schritt.log" 2>&1 || fail "START-002/AK2: Befehl der README scheitert: ${befehle[$i]}"
done
# Der letzte Befehl startet das Programm im Vordergrund; die Prüfung lässt ihn im Hintergrund laufen.
als "${befehle[$letzter]}" >"$pruefung/server.log" 2>&1 &
bis=$(( $(date +%s) + 30 ))
until grep -q 'lauscht auf http://127.0.0.1:8787' "$pruefung/server.log"; do
    [ "$(date +%s)" -lt "$bis" ] || fail "DIST-019/AK1: keine Adresse an 127.0.0.1 genannt"
    sleep 0.2
done
curl -fsS http://127.0.0.1:8787/api/bereit >/dev/null 2>"$pruefung/curl.log" || fail "DIST-019/AK1: Schnittstelle antwortet nicht"
seite=$(curl -fsS http://127.0.0.1:8787/ 2>"$pruefung/curl.log") || fail "DIST-019/AK1: Oberfläche antwortet nicht"
grep -qi '<!doctype html' <<<"$seite" || fail "DIST-019/AK1: Oberfläche liefert keine Seite"
als "./infvr-server/infvr-ctl status" >"$pruefung/ctl.log" 2>&1 || fail "DIST-019/AK1: infvr-ctl erreicht den Dienst nicht"

# --- AK8: alles im Programmordner -------------------------------------------------------
ordner=/home/tester/probe/infvr-server
for programm in infvr-server infvr-ctl; do
    als "./infvr-server/$programm --dirs" >"$pruefung/dirs.log" 2>&1
    grep -q "^INFVR_DATA_DIR=$ordner/daten$" "$pruefung/dirs.log" \
        && grep -q "^INFVR_CONFIG_DIR=$ordner/konfiguration$" "$pruefung/dirs.log" \
        || fail "DIST-019/AK8: $programm nutzt nicht den Programmordner: $(cat "$pruefung/dirs.log")"
done
[ -e "$ordner/daten/infvr-server.lock" ] || fail "DIST-019/AK8: keine Sperre im Programmordner"
for xdg in .config/infvr .local/share/infvr .cache/infvr .local/state/infvr; do
    [ -e "/home/tester/$xdg" ] && fail "DIST-019/AK8: Daten unter ~/$xdg angelegt"
done

# --- AK5: keine zweite Instanz ---------------------------------------------------------
als "./infvr-server/infvr-server" >"$pruefung/zweiter.log" 2>&1 || fail "DIST-019/AK5: zweiter Start endet mit Fehler"
grep -q 'läuft bereits.*http://127.0.0.1:8787' "$pruefung/zweiter.log" || fail "DIST-019/AK5: zweiter Start nennt die Adresse der laufenden Instanz nicht"
[ "$(pgrep -c -u tester -x infvr-server)" = 1 ] || fail "DIST-019/AK5: mehr als eine Instanz läuft"

# --- AK3: Benutzerdienst ohne Administratorrechte --------------------------------------
install -d -o tester -g tester /home/tester/bin
cat >/home/tester/bin/systemctl <<'EOF'
#!/bin/sh
echo "$*" >> "$HOME/systemctl.log"
EOF
chmod 755 /home/tester/bin/systemctl
als "./infvr-server/infvr-server dienst einrichten" >"$pruefung/dienst.log" 2>&1 || fail "DIST-019/AK3: dienst einrichten"
unit=/home/tester/.config/systemd/user/infvr-server.service
[ -f "$unit" ] && [ "$(stat -c %U "$unit")" = tester ] || fail "DIST-019/AK3: keine Dienstdatei des Benutzers"
grep -q '^ExecStart="/home/tester/probe/infvr-server/infvr-server"$' "$unit" || fail "DIST-019/AK3: Dienstdatei nennt das Programm nicht: $(cat "$unit")"
grep -q -- '--user enable --now infvr-server.service' /home/tester/systemctl.log || fail "DIST-019/AK3: Dienst nicht eingeschaltet"
als "./infvr-server/infvr-server dienst entfernen" >>"$pruefung/dienst.log" 2>&1 || fail "DIST-019/AK3: dienst entfernen"
[ ! -e "$unit" ] || fail "DIST-019/AK3: Dienstdatei bleibt nach dem Entfernen"

pkill -u tester -x infvr-server
echo "OK ($distro): Schnellstart Eigenständiges Programm aus der README, Adresse an 127.0.0.1, nur Systembibliotheken ($bibliotheken), eine Instanz, Benutzerdienst ohne Administratorrechte"
