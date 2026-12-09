#!/bin/sh
# Startschritt des Containers (DIST-011/AK2, DIST-013/AK6).
#
# Läuft als root und gibt die Rechte ab, bevor das Programm startet:
#  1. Der Dienst läuft als Eigentümer von /daten. Ein neues Volume gehört dem Benutzer
#     infvr; ein eingehängter Ordner des Rechners behält seinen Eigentümer, damit die
#     Dateien dort dem Anwender gehören. Ein Ordner, der root gehört (von Docker frisch
#     angelegt), wird dem Benutzer infvr übergeben.
#  2. Der Dienst erhält die Gruppen der durchgereichten GPU-Geräte als Zusatzgruppen.
#     Der Anwender muss keine Gruppennummern ermitteln.
# Mit `--user` gestartet (nicht root) entfällt beides; das Programm startet unverändert.
set -eu
. /usr/local/lib/infvr/geraetegruppen.sh

if [ "$(id -u)" != 0 ]; then
    exec "$@"
fi

daten=/daten
mkdir -p "$daten"
uid=$(stat -c %u "$daten")
gid=$(stat -c %g "$daten")
if [ "$uid" = 0 ]; then
    uid=$(id -u infvr)
    gid=$(id -g infvr)
    chown "$uid:$gid" "$daten"
fi

# Laufzeitverzeichnis (Socket, Sperre) bei jedem Start neu: nichts davon ist bleibend.
laufzeit=${INFVR_RUNTIME_DIR:-/run/infvr}
rm -rf "$laufzeit"
mkdir -p "$laufzeit" "$HOME"
chown "$uid:$gid" "$laufzeit" "$HOME"
chmod 700 "$laufzeit"

gruppen=$(geraetegruppen /dev | paste -sd, -)
if [ -n "$gruppen" ]; then
    exec setpriv --reuid "$uid" --regid "$gid" --groups "$gruppen" -- "$@"
fi
exec setpriv --reuid "$uid" --regid "$gid" --clear-groups -- "$@"
