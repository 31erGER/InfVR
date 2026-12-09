#!/usr/bin/env bash
# Prüft die gebaute Oberfläche darauf, dass sie für ihre Gestaltung nichts aus dem Netz
# lädt und die mitgelieferten Schriften ihren Lizenztext tragen (UI-005/AK1, DIST-005/AK2).
#
# Aufruf:  tools/check-netz.sh [<Ordner der gebauten Oberfläche>]   (Vorgabe frontend/dist;
#          Teil von tools/test.sh nach dem Bau der Oberfläche)
#   - HTML: keine Skripte, Stile, Bilder oder Schriften von fremden Adressen
#   - CSS: kein url() und kein @import auf eine Adresse im Netz
#   - JS: kein Laden von einer Adresse im Netz (fetch, WebSocket, import, src); keine
#     bekannten Schrift- und Paketverteiler
#   - Schriften: jede Datei, auf die das CSS zeigt, liegt bei; jede beiliegende Schrift hat
#     einen Lizenztext (OFL-<schrift>.txt)
# Erfolg: eine Zeile. Fehler: je Fund eine Zeile, Exit-Code 1. Braucht nur Bash und grep.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
export LC_ALL=C.UTF-8
ordner=${1:-frontend/dist}
[ -f "$ordner/index.html" ] || { echo "FEHLER: keine gebaute Oberfläche unter $ordner (index.html fehlt)"; exit 1; }

funde=()
fund() { funde+=("FEHLER (UI-005/AK1): $*"); }

# Adressen, die nicht ins Netz gehen: relativ, absolut im Paket, data:, Loopback
extern='(https?:|wss?:)?//([^/"'"'"'[:space:])]*)'
lokal='^(https?:|wss?:)?//(127\.0\.0\.1|localhost|\[::1\])([:/]|$)'

html=$(find "$ordner" -type f -name '*.html')
css=$(find "$ordner" -type f -name '*.css')
js=$(find "$ordner" -type f \( -name '*.js' -o -name '*.mjs' \))

# HTML: Attribute, die etwas laden
while IFS= read -r z; do
    [ -n "$z" ] || continue
    adresse=$(echo "$z" | grep -oE "$extern" | head -n1)
    echo "$adresse" | grep -qE "$lokal" || fund "HTML lädt von außen: $z"
done < <(echo "$html" | xargs -r grep -oHE "(src|href|srcset|poster|data)=[\"']?(https?:|wss?:)?//[^\"' >]*" 2>/dev/null)

# CSS: url() und @import
while IFS= read -r z; do
    [ -n "$z" ] || continue
    fund "CSS lädt von außen: $z"
done < <(echo "$css" | xargs -r grep -oHE "(url\([\"']?(https?:)?//[^)\"']*|@import[^;]*(https?:)?//[^;]*)" 2>/dev/null \
    | grep -vE "url\([\"']?(https?:)?//(127\.0\.0\.1|localhost|\[::1\])")

# JS: Laden von einer Adresse im Netz
laden="(fetch|WebSocket|EventSource|import|importScripts|sendBeacon)\([[:space:]]*[\"'\`](https?:|wss?:)?//[^\"'\`]*|\.(src|href)[[:space:]]*=[[:space:]]*[\"'\`](https?:)?//[^\"'\`]*"
while IFS= read -r z; do
    [ -n "$z" ] || continue
    adresse=$(echo "$z" | grep -oE "$extern" | head -n1)
    echo "$adresse" | grep -qE "$lokal" || fund "Skript lädt von außen: $z"
done < <(echo "$js" | xargs -r grep -oHE "$laden" 2>/dev/null)

# bekannte Verteiler für Schriften und Pakete, gleich wo sie stehen
verteiler='fonts\.googleapis\.com|fonts\.gstatic\.com|use\.typekit\.net|rsms\.me|unpkg\.com|cdn\.jsdelivr\.net|cdnjs\.cloudflare\.com|esm\.sh|fonts\.bunny\.net'
while IFS= read -r z; do
    [ -n "$z" ] || continue
    fund "Verweis auf einen Verteiler: $z"
done < <(echo -e "$html\n$css\n$js" | xargs -r grep -oHE "$verteiler" 2>/dev/null | sort -u)

# Schriften: Verweise im CSS zeigen auf beiliegende Dateien
schriften=0
while IFS= read -r pfad; do
    [ -n "$pfad" ] || continue
    schriften=$((schriften + 1))
    [ -f "$ordner/${pfad#/}" ] || fund "Schrift fehlt im Paket: $pfad"
done < <(echo "$css" | xargs -r grep -ohE "url\([\"']?[^)\"']*\.(woff2?|ttf|otf)" 2>/dev/null | sed -E "s/^url\([\"']?//" | sort -u)
[ "$schriften" -gt 0 ] || fund "das CSS nennt keine mitgelieferte Schrift (Spec v1.7 §3.5)"

# jede beiliegende Schrift mit Lizenztext
dateien=0
while IFS= read -r datei; do
    [ -n "$datei" ] || continue
    dateien=$((dateien + 1))
    name=$(basename "$datei")
    name=${name%%-latin*}
    lizenz="$(dirname "$datei")/OFL-$name.txt"
    if [ ! -f "$lizenz" ]; then
        fund "Lizenztext fehlt für $datei (erwartet $lizenz)"
    elif ! grep -q 'SIL Open Font License' "$lizenz"; then
        fund "$lizenz ist kein Text der SIL Open Font License"
    fi
done < <(find "$ordner" -type f \( -name '*.woff2' -o -name '*.woff' -o -name '*.ttf' -o -name '*.otf' \) | sort)

if [ "${#funde[@]}" -gt 0 ]; then
    printf '%s\n' "${funde[@]}"
    exit 1
fi
echo "OK: gebaute Oberfläche lädt nichts aus dem Netz; $dateien Schriften mit Lizenztext (UI-005/AK1)"
