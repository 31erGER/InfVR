#!/usr/bin/env bash
# Prüft alle von Git verfolgten Dateien auf versehentlich eingecheckte Geheimnisse,
# Hardware-UUIDs, Laufzeit-/Statistikdateien oder persönliche Benutzerpfade.
# Aufruf: bash tools/check-privat.sh
set -euo pipefail
cd "$(dirname "$0")/.."

fehler=0

pruefe_muster() {
    local beschreibung="$1"
    local muster="$2"
    shift 2
    local treffer
    treffer=$(git grep -n -E "$muster" -- ':!Cargo.lock' ':!frontend/package-lock.json' ':!tools/check-privat.sh' "$@" || true)
    if [ -n "$treffer" ]; then
        echo "FEHLER ($beschreibung):"
        echo "$treffer" | sed 's/^/  /'
        fehler=1
    fi
}

# 1. API-Schlüssel, Token und private Schlüssel
pruefe_muster "API-Schlüssel oder privater Schlüssel" \
    '(hf_[A-Za-z0-9]{16,}|ghp_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|sk-[A-Za-z0-9]{20,}|BEGIN (RSA |EC |OPENSSH |DSA )?PRIVATE KEY)'

# 2. Echte GPU-UUIDs (Platzhalter wie GPU-HIER_DEINE_UUID bleiben zulässig)
pruefe_muster "Echte GPU-UUID" \
    'GPU-[0-9a-fA-F]{12,}'

# 3. Verfolgte Laufzeit-, Statistik-, Geheimnis- oder IDE-Dateien
laufzeit=$(git ls-files | grep -E '(^|/)\.env($|\.)|(^|/)\.idea/|(^|/)\.vscode/|\.jsonl$|^(daten|konfiguration|protokolle|zwischenspeicher)/' || true)
if [ -n "$laufzeit" ]; then
    echo "FEHLER (Laufzeit-, Statistik-, Geheimnis- oder IDE-Dateien in Git verfolgt):"
    echo "$laufzeit" | sed 's/^/  /'
    fehler=1
fi

# 4. Persönliche /home/<benutzer>-Pfade außerhalb bekannter Platzhalter
home_treffer=$(git grep -n -o -E '/home/[A-Za-z0-9._-]+' -- ':!Cargo.lock' ':!frontend/package-lock.json' ':!tools/check-privat.sh' || true)
persoenlich=$(printf '%s\n' "$home_treffer" \
    | grep -v -E ':/home/(u|a|b|anna|benutzer|user|infvr|tester|runner|ubuntu|debian|name|DEINNAME)$' \
    | grep -v '^$' || true)
if [ -n "$persoenlich" ]; then
    echo "FEHLER (Persönlicher /home/<benutzer>-Pfad in verfolgter Datei):"
    echo "$persoenlich" | sed 's/^/  /'
    fehler=1
fi

if [ "$fehler" -ne 0 ]; then
    exit 1
fi
echo "OK: Keine Geheimnisse, Hardware-UUIDs, Laufzeitdateien oder persönlichen Pfade in verfolgten Dateien."
