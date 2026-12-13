#!/usr/bin/env bash
# Dienst zuerst (DEV-006/AK2, Spec v1.8 §4.1): Seit Beginn der Phase 9 ist unter frontend/src
# nichts geändert außer den erzeugten Schnittstellentypen (lib/generated) und ihrem Re-Export
# in lib/types.ts. Ausgangspunkt ist die Commit-Kennung in tools/freigabe-basis.txt.
# Mit der Freigabe der Phase 11 (Entscheidung „Freigabe der Phase 11“ mit Status angenommen,
# E-025) entfällt diese Prüfung.
# DIST-018/AK4: Bis Phase 12 erhält die Hülle keine neuen Funktionen; unter
# crates/app-tauri/src ist seit der Basis nichts geändert. Eine Fehlerbehebung dort setzt die
# Basis mit Begründung neu. Ab Phase 12 (PHASE in tools/test.sh, DIST-020) entfällt auch diese
# Prüfung.
#
# Aufruf:  tools/check-freigabe.sh          (Teil von tools/test.sh; braucht Bash und git)
#   Betrachtet Commits seit der Basis, den Arbeitsstand und neue, nicht verfolgte Dateien.
#   In lib/types.ts sind nur Zeilen der Form „export type … from './generated/…';" erlaubt.
# Erfolg: eine Zeile. Fehler: die betroffenen Dateien, Exit-Code 1.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
export LC_ALL=C

# Im Container gehören die eingebundenen Quellen einem anderen Benutzer.
g() { git -c safe.directory='*' "$@"; }

basis=$(grep -oE '^[0-9a-f]{7,40}' tools/freigabe-basis.txt 2>/dev/null | head -n1)
[ -n "$basis" ] || { echo "FEHLER: keine Commit-Kennung in tools/freigabe-basis.txt (DEV-006/AK2)"; exit 1; }
g cat-file -e "$basis^{commit}" 2>/dev/null \
    || { echo "FEHLER: Commit $basis aus tools/freigabe-basis.txt ist unbekannt (DEV-006/AK2)"; exit 1; }

geaendert=$(
    {
        g diff --name-only "$basis" -- frontend/src
        g ls-files --others --exclude-standard -- frontend/src
    } | sort -u | grep -vE '^frontend/src/lib/generated/|^frontend/src/lib/types\.ts$'
)

# Re-Export: hinzugefügte oder entfernte Zeilen in lib/types.ts
fremd=$(g diff -U0 "$basis" -- frontend/src/lib/types.ts \
    | grep -E '^[+-]' | grep -vE '^(\+\+\+|---) ' \
    | grep -vE "^[+-]export type \{ [A-Za-z0-9_]+( as [A-Za-z0-9_]+)? \} from '\./generated/[A-Za-z0-9_]+';$" \
    | grep -vE '^[+-][[:space:]]*$')

phase=$(grep -oE '^PHASE=[0-9]+' tools/test.sh 2>/dev/null | head -n1 | cut -d= -f2)
if [ "${phase:-0}" -ge 12 ]; then
    echo "OK: Phase $phase – Ansichten und Hülle dürfen sich ändern (DEV-006 erfüllt, DIST-018/AK4 gilt bis Phase 12)"
    exit 0
fi

huelle=$(g diff --name-only "$basis" -- crates/app-tauri/src; g ls-files --others --exclude-standard -- crates/app-tauri/src)
if [ -n "$huelle" ]; then
    echo "FEHLER: DIST-018/AK4 – die Hülle ist seit $basis geändert (bis Phase 12 keine neuen Funktionen):"
    sort -u <<<"$huelle" | sed 's/^/  /'
    exit 1
fi

# DEV-006/AK5: Freigabe der Phase 11 als angenommene Entscheidung
freigabe=$(grep -l '^# E-[0-9]* — Freigabe der Phase 11' decisions/*.md 2>/dev/null | head -n1)
if [ -n "$freigabe" ] && grep -q '^- \*\*Status:\*\* angenommen' "$freigabe"; then
    echo "OK: Phase 11 freigegeben ($freigabe), Hülle seit ${basis:0:7} unverändert (DEV-006/AK5, DIST-018/AK4)"
    exit 0
fi

if [ -n "$geaendert" ] || [ -n "$fremd" ]; then
    echo "FEHLER: DEV-006/AK2 – unter frontend/src ist seit $basis mehr geändert als die erzeugten Typen:"
    [ -n "$geaendert" ] && sed 's/^/  /' <<<"$geaendert"
    [ -n "$fremd" ] && { echo "  frontend/src/lib/types.ts, Zeilen, die kein Re-Export sind:"; sed 's/^/    /' <<<"$fremd"; }
    echo "Ansichten für die Phasen 9 und 10 entstehen erst nach der Freigabe (E-003)."
    exit 1
fi
echo "OK: Dienst zuerst – unter frontend/src seit ${basis:0:7} nur erzeugte Typen geändert, Hülle unverändert (DEV-006/AK2, DIST-018/AK4)"
