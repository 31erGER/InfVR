#!/usr/bin/env bash
# Prüft, dass jedes Akzeptanzkriterium der umgesetzten Phasen einen automatisierten Test
# oder eine automatisierte Prüfung mit seiner Kennung hat (DEV-003/AK1).
#
# Aufruf:  tools/check-ak.sh [<Phase>]        (Vorgabe 1; Teil von tools/test.sh)
#   Betrachtet alle Requirements aus req/18 mit Phase <= <Phase> (ohne zurückgestellte).
#   Kennungen werden in crates/, tools/, container/, decisions/_tools/, Cargo.toml und den Tests der
#   Oberfläche gesucht, z. B. "PROC-003/AK4" oder "PROC-008/AK2, AK4".
#   Bewusste Lücken stehen mit Begründung in tools/ak-luecken.txt ("ID/AKn  Begründung").
# Exit-Code 1, wenn ein Kriterium weder getestet noch als Lücke begründet ist.
# Braucht nur Bash und die üblichen Textwerkzeuge.
set -uo pipefail
cd "$(dirname "$0")/.."
export LC_ALL=C
phase=${1:-1}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# --- Requirements und ihre AKs -------------------------------------------------------
awk -v max="$phase" '
    /^### [A-Z]+-[0-9][0-9][0-9] / { id = $2; ph = 0; status = ""; next }
    /^##? /                        { id = ""; next }
    id == ""                       { next }
    {
        if (match($0, /\*\*Phase:\*\*[ \t]+[0-9]+/)) {
            t = substr($0, RSTART, RLENGTH); sub(/.*[ \t]/, "", t); ph = t + 0
        }
        if (match($0, /\*\*Status:\*\*[ \t]+[^ \t]+/)) {
            status = substr($0, RSTART, RLENGTH); sub(/.*[ \t]/, "", status)
        }
        if (match($0, /^[ \t]+- AK[0-9]+:/)) {
            t = substr($0, RSTART, RLENGTH); gsub(/[^0-9]/, "", t)
            if (ph > 0 && ph <= max && status != "zurückgestellt" && status != "verworfen")
                print id "/AK" t
        }
    }' req/18-zielprodukt-engine-launcher.md | sort -u >"$tmp/gewollt"
[ -s "$tmp/gewollt" ] || { echo "FEHLER: keine Akzeptanzkriterien bis Phase $phase in req/18 gefunden"; exit 1; }

# --- Kennungen in Tests und Prüfungen ------------------------------------------------
# Liest Text von der Standardeingabe; "ID/AK1, AK2 und AK3" zählt für alle drei.
kennungen() {
    tr '\n' ' ' \
        | grep -oE '[A-Z]+-[0-9]{3}/AK[0-9]+([[:space:]]*(,|und)[[:space:]]*AK[0-9]+)*' \
        | awk '{
            id = $0; sub(/\/.*/, "", id); rest = $0
            while (match(rest, /AK[0-9]+/)) {
                print id "/" substr(rest, RSTART, RLENGTH)
                rest = substr(rest, RSTART + RLENGTH)
            }
        }'
}

{
    find crates tools container decisions/_tools -type f \
        \( -name '*.rs' -o -name '*.sh' -o -name '*.ps1' -o -name '*.toml' -o -name '*.Dockerfile' \) \
        ! -name 'check-ak.*' -print
    echo Cargo.toml
    find frontend/src -type f -name '*.test.ts' 2>/dev/null
} | while IFS= read -r datei; do
    case "$datei" in
        # In Rust zählt nur Testcode: Dateien unter tests/ oder alles ab #[cfg(test)].
        */tests/*.rs) cat "$datei" ;;
        *.rs) awk 'f || /#\[cfg\(test\)\]/ { f = 1; print }' "$datei" ;;
        *) cat "$datei" ;;
    esac
    echo
done | kennungen | sort -u >"$tmp/getestet"

# --- Begründete Lücken ---------------------------------------------------------------
grep -oE '^[[:space:]]*[A-Z]+-[0-9]{3}/AK[0-9]+[[:space:]]+[^[:space:]]' tools/ak-luecken.txt 2>/dev/null \
    | grep -oE '[A-Z]+-[0-9]{3}/AK[0-9]+' | sort -u >"$tmp/luecken"

comm -23 "$tmp/gewollt" "$tmp/getestet" >"$tmp/ungetestet"
comm -23 "$tmp/ungetestet" "$tmp/luecken" >"$tmp/fehlt"
comm -12 "$tmp/ungetestet" "$tmp/luecken" >"$tmp/offen"
comm -12 "$tmp/luecken" "$tmp/getestet" >"$tmp/veraltet"

if [ -s "$tmp/fehlt" ]; then
    echo "FEHLER: $(wc -l <"$tmp/fehlt") Akzeptanzkriterien bis Phase $phase ohne Test und ohne begründete Lücke:"
    sed 's/^/  /' "$tmp/fehlt"
    exit 1
fi
gesamt=$(wc -l <"$tmp/gewollt")
offen=$(wc -l <"$tmp/offen")
echo "OK: Phase <= $phase: $((gesamt - offen)) von $gesamt Akzeptanzkriterien mit Test, $offen begründete Lücken (tools/ak-luecken.txt)"
if [ -s "$tmp/veraltet" ]; then
    echo "Hinweis: inzwischen getestet, aus ak-luecken.txt entfernen: $(paste -sd, "$tmp/veraltet" | sed 's/,/, /g')"
fi
