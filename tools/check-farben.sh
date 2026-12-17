#!/usr/bin/env bash
# Findet feste Farbwerte in der Oberfläche (UI-001/AK6, UI-013/AK1, Spec v1.7 §3, v1.13 §5).
# Farbwerte stehen nur in den Farbdefinitionen frontend/src/app.css (bisherige Oberfläche) und
# frontend/src/ui.css (neue Oberfläche); Ansichten verwenden ihre Variablen.
#
# Aufruf:  tools/check-farben.sh [<Ordner>]   (Vorgabe frontend/src; Teil von tools/test.sh)
#   Durchsucht .svelte, .ts, .js, .css und .html außer app.css, ui.css, den erzeugten
#   Schnittstellentypen und den Tests. Gefunden werden Hex-Farben, rgb(), rgba(), hsl(),
#   hsla() und benannte Farben in Farbeigenschaften.
# Erfolg: eine Zeile. Fehler: je Fund eine Zeile, Exit-Code 1. Braucht nur Bash und grep.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
export LC_ALL=C
ordner=${1:-frontend/src}

dateien=$(find "$ordner" -type f \( -name '*.svelte' -o -name '*.ts' -o -name '*.js' -o -name '*.css' -o -name '*.html' \) \
    ! -path '*/generated/*' ! -name 'app.css' ! -name 'ui.css' ! -name '*.test.ts' ! -path '*/test/*' | sort)
[ -n "$dateien" ] || { echo "FEHLER: keine Dateien unter $ordner"; exit 1; }

# Hex-Farbe mit 3, 4, 6 oder 8 Stellen, nicht Teil eines Worts ({#each}, #id-Anker u. ä.
# enden nicht nach einer gültigen Länge an einer Wortgrenze oder stehen nach "{").
hex='(^|[^{&[:alnum:]_/-])#([[:xdigit:]]{8}|[[:xdigit:]]{6}|[[:xdigit:]]{4}|[[:xdigit:]]{3})([^[:alnum:]_-]|$)'
funk='(^|[^[:alnum:]_-])(rgba?|hsla?)\('
namen='(color|background|background-color|border|border-color|outline|fill|stroke)[[:space:]]*:[^;"]*[^[:alnum:]_-](white|black|red|green|blue|gray|grey|orange|yellow|purple|silver|navy|teal)([^[:alnum:]_-]|$)'

funde=$(echo "$dateien" | xargs grep -nHE -e "$hex" -e "$funk" -e "$namen" 2>/dev/null)
if [ -n "$funde" ]; then
    echo "$funde" | sed 's/^/FEHLER: fester Farbwert (UI-001\/AK6): /'
    exit 1
fi
echo "OK: keine festen Farbwerte in $(echo "$dateien" | wc -l) Dateien der Oberfläche (UI-001/AK6)"
