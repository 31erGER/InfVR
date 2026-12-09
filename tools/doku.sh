#!/usr/bin/env bash
# Prüft die Dokumentation gegen Programm und Dateien (START-001, START-002/AK2,
# DIST-016/AK3, DIST-009/AK3, DIST-010/AK2, START-006). Teil der Gesamtprüfung; braucht
# nur Bash und die üblichen Textwerkzeuge.
#
#   tools/doku.sh
#
# Erfolg: eine Zeile. Fehler: je Befund eine Zeile, Exit-Code 1.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
export LC_ALL=C
befunde=0
melde() { echo "FEHLER: $1"; befunde=$((befunde + 1)); }
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

for datei in README.md docs/installation.md docs/fehlersuche.md docs/entwicklung.md; do
    [ -f "$datei" ] || { echo "FEHLER: $datei fehlt"; exit 1; }
done

# --- Schnellstart -------------------------------------------------------------------
# START-001/AK1 bis AK4: Form der drei Wege
bash tools/schnellstart.sh form >"$tmp/form" 2>&1 || { cat "$tmp/form"; befunde=$((befunde + 1)); }
# START-002/AK2: Eine verletzte Form lässt die Prüfung scheitern – Gegenproben mit einem
# vierten Befehl und mit einem zu langen Befehl.
awk '{ print } /^chmod \+x / { print "echo vierter Befehl" }' README.md >"$tmp/vier.md"
if cmp -s README.md "$tmp/vier.md" || INFVR_README="$tmp/vier.md" bash tools/schnellstart.sh form >/dev/null 2>&1; then
    melde "START-002/AK2: ein vierter Befehl im Schnellstart fällt der Prüfung nicht auf"
fi
awk '/^chmod \+x / { printf "%s", $0; for (i = 0; i < 90; i++) printf "x"; print ""; next } { print }' README.md >"$tmp/lang.md"
if INFVR_README="$tmp/lang.md" bash tools/schnellstart.sh form >/dev/null 2>&1; then
    melde "START-002/AK2: ein Befehl mit mehr als 100 Zeichen fällt der Prüfung nicht auf"
fi
# START-002/AK3: Die Prüfung richtet nur die Download-Adresse auf lokale Dateien (und wählt
# das Profil ohne GPU); sonst bleiben die Befehle wörtlich.
for weg in deb appimage container; do
    bash tools/schnellstart.sh befehle "$weg" >"$tmp/roh"
    INFVR_DOWNLOAD=file:///lokal INFVR_PROFIL=cpu bash tools/schnellstart.sh befehle "$weg" \
        | sed 's|file:///lokal|https://github.com/31erGER/InfVR/releases/latest/download|; s/--profile cpu/--profile amd/' >"$tmp/zurueck"
    [ -s "$tmp/roh" ] && cmp -s "$tmp/roh" "$tmp/zurueck" \
        || melde "START-002/AK3: die Prüfung verändert die Befehle des Wegs $weg über Adresse und Profil hinaus"
    grep -q 'releases/latest/download/' "$tmp/roh" || melde "START-002/AK3: der Weg $weg lädt nicht von der Adresse der Veröffentlichung"
done

# --- Variablen ----------------------------------------------------------------------
# DIST-016/AK3: Die Installationsanleitung enthält die Tabelle der Variablen genau einmal;
# jede dort genannte Variable kommt im Programm vor und umgekehrt.
anleitung=docs/installation.md
grep -rhoE 'env: "INFVR_[A-Z_]+"' crates/*/src | grep -oE 'INFVR_[A-Z_]+' | sort -u >"$tmp/programm"
awk '/^## / { drin = ($0 ~ /^## Variablen der Programme/) } drin && /^\| `INFVR_/' "$anleitung" \
    | grep -oE '^\| `INFVR_[A-Z_]+`' | grep -oE 'INFVR_[A-Z_]+' | sort >"$tmp/tabelle"
[ "$(grep -c '^## Variablen der Programme' "$anleitung")" = 1 ] || melde "DIST-016/AK3: $anleitung braucht genau einen Abschnitt „Variablen der Programme“"
[ -z "$(uniq -d "$tmp/tabelle")" ] || melde "DIST-016/AK3: Variable mehrfach in der Tabelle: $(uniq -d "$tmp/tabelle" | paste -sd' ' -)"
fehlt=$(comm -23 "$tmp/programm" "$tmp/tabelle" | paste -sd' ' -)
zuviel=$(comm -13 "$tmp/programm" "$tmp/tabelle" | paste -sd' ' -)
[ -z "$fehlt" ] || melde "DIST-016/AK3: Variable des Programms fehlt in der Tabelle von $anleitung: $fehlt"
[ -z "$zuviel" ] || melde "DIST-016/AK3: Variable in der Tabelle von $anleitung kommt in keinem Programm vor: $zuviel"
while IFS= read -r variable; do
    n=$(cat README.md docs/*.md | grep -cE "^\| \`$variable\`")
    [ "$n" = 1 ] || melde "DIST-016/AK3: $variable steht in $n Tabellenzeilen der Dokumentation statt in einer"
done <"$tmp/programm"
# Dasselbe für die Variablen der Compose-Datei (DIST-013/AK2).
grep -oE '\$\{INFVR_[A-Z_]+' compose.yaml | grep -oE 'INFVR_[A-Z_]+' | sort -u >"$tmp/compose"
awk '/^#+ / { drin = ($0 ~ /Variablen der Compose-Datei/) } drin && /^\| `INFVR_/' "$anleitung" \
    | grep -oE '^\| `INFVR_[A-Z_]+`' | grep -oE 'INFVR_[A-Z_]+' | sort -u >"$tmp/compose-tabelle"
cmp -s "$tmp/compose" "$tmp/compose-tabelle" \
    || melde "DIST-013/AK2: Variablen der Compose-Datei und ihre Tabelle in $anleitung weichen ab: $(comm -3 "$tmp/compose" "$tmp/compose-tabelle" | paste -sd' ' -)"

# --- Einzelne Zusagen der Requirements ----------------------------------------------
# DIST-009/AK3: Die Installationsanleitung nennt die Orte der Daten des Benutzers.
for ort in '~/.config/infvr' '~/.local/share/infvr' '~/.cache/infvr' '~/.local/state/infvr'; do
    grep -qF "$ort" "$anleitung" || melde "DIST-009/AK3: $anleitung nennt den Ort $ort nicht"
done
# DIST-010/AK2: Die Fehlersuche nennt den Start ohne FUSE in einem Satz.
[ "$(grep -c -- '--appimage-extract-and-run' docs/fehlersuche.md)" = 1 ] \
    || melde "DIST-010/AK2: docs/fehlersuche.md nennt --appimage-extract-and-run nicht in genau einem Satz"
# START-006/AK1, AK2: Die Befehle für Mitentwickler sind dokumentiert und vorhanden.
for skript in tools/dev.sh tools/test.sh; do
    grep -qF "$skript" docs/entwicklung.md && [ -f "$skript" ] || melde "START-006: $skript fehlt oder ist in docs/entwicklung.md nicht genannt"
done
# START-006/AK4: Die Aufrufer für Windows enthalten keine eigene Logik, sie rufen die
# Shell-Skripte im Werkzeug-Container auf.
for aufrufer in test-container dev dev-server package check-ak leistung test-vllm; do
    datei=tools/$aufrufer.ps1
    [ -f "$datei" ] && grep -q 'werkzeug\.ps1' "$datei" || melde "START-006/AK4: $datei ruft nicht das Shell-Skript über tools/werkzeug.ps1 auf"
    [ "$(grep -cvE '^\s*(#|$)' "$datei" 2>/dev/null || echo 99)" -le 12 ] || melde "START-006/AK4: $datei enthält mehr als einen dünnen Aufruf"
done

# --- Verweise und Versionen -----------------------------------------------------------
# Jeder Verweis auf eine Datei des Projekts führt zu einer vorhandenen Datei.
for datei in README.md docs/*.md; do
    ordner=$(dirname "$datei")
    for ziel in $(grep -oE '\]\([^)#]+' "$datei" | sed 's/^](//' | grep -vE '^(https?:|mailto:)'); do
        [ -e "$ordner/$ziel" ] || melde "$datei verweist auf $ziel, das es nicht gibt"
    done
done
# Eine Version: Cargo.toml und die Paketbeschreibung der Desktop-App nennen dieselbe.
version=$(bash tools/release.sh version)
[ "$(sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' crates/app-tauri/tauri.conf.json | head -n1)" = "$version" ] \
    || melde "Version in crates/app-tauri/tauri.conf.json weicht von Cargo.toml ($version) ab"

[ "$befunde" = 0 ] || exit 1
echo "OK: Dokumentation: Schnellstart in Form, Variablentabellen stimmen mit Programm und Compose-Datei überein, Verweise führen zu Dateien"
