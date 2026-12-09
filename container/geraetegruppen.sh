# Gruppen der in den Container durchgereichten GPU-Geräte (DIST-013/AK6).
#
# Die Gruppen `render` und `video` haben auf jedem Rechner andere Nummern, und im Container
# zählt die Nummer, nicht der Name. Deshalb werden die Nummern von den Gerätedateien selbst
# gelesen: /dev/kfd und /dev/dri/* (AMD), /dev/nvidia* (NVIDIA). Das sind Namen des
# Linux-Kerns und der Treiber, kein Wissen über eine Engine.
#
# Wird vom Startschritt eingebunden (container/entrypoint.sh). Ausgabe: je Zeile eine
# Gruppennummer, ohne Doppelte und ohne die Gruppe 0 (root).
geraetegruppen() {
    wurzel=${1:-/dev}
    for geraet in "$wurzel"/kfd "$wurzel"/dri/renderD* "$wurzel"/dri/card* "$wurzel"/nvidia*; do
        if [ -e "$geraet" ]; then
            gruppe=$(stat -c %g "$geraet")
            if [ "$gruppe" != 0 ]; then
                echo "$gruppe"
            fi
        fi
    done | sort -un
}
