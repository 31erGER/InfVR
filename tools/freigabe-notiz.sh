#!/usr/bin/env bash
# Freigabenotiz einer Server-Archiv-Version als Markdown (DIST-019/AK9).
#
# Erzeugt die Versionsnotiz, die tools/server-archiv.sh beim Bau einer Version
# zusätzlich zum Archiv ausgibt: einmal im Archiv als
# infvr-server/RELEASE-<Version>.md und einmal als Begleitdatei neben dem Archiv
# in dist/ als dist/infvr-server-<Version>-x86_64-linux.md. Titel und alle
# Angaben tragen die Versionsnummer; die Begleitdatei nennt zusätzlich Größe
# und Prüfsumme des Archivs, die eine Notiz im Archiv nicht kennen kann.
# Lizenz kommt aus Cargo.toml, die Änderungen aus dem Abschnitt der Version in
# CHANGELOG.md; nichts wird geraten.
#
# Aufruf (aus dem Projektwurzelverzeichnis):
#   tools/freigabe-notiz.sh <Version> <Zieldatei> [--archiv <Pfad>] \
#       [--revision <Git-Kurz-Commit>] [--zeit <UTC-ISO-8601>]
# Ohne --revision wird INFVR_BUILD_COMMIT bzw. der aktuelle Git-Stand gelesen,
# ohne --zeit die aktuelle UTC-Zeit. Braucht nur Bash, awk, stat und sha256sum.
set -uo pipefail

fail() { echo "FEHLER: $1" >&2; exit 1; }

version=${1:-} ziel=${2:-}
[ -n "$version" ] && [ -n "$ziel" ] || fail "Aufruf: tools/freigabe-notiz.sh <Version> <Zieldatei> [--archiv <Pfad>] [--revision <Commit>] [--zeit <UTC-ISO-8601>]"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "Erwartet eine Versionsnummer X.Y.Z; erhalten: $version"
shift 2

archiv='' revision='' zeit=''
while [ $# -gt 0 ]; do
    case "$1" in
        --archiv)   [ $# -ge 2 ] || fail "--archiv braucht einen Pfad"; archiv=$2; shift 2 ;;
        --revision) [ $# -ge 2 ] || fail "--revision braucht einen Wert"; revision=$2; shift 2 ;;
        --zeit)     [ $# -ge 2 ] || fail "--zeit braucht einen Wert"; zeit=$2; shift 2 ;;
        *) fail "Unbekannte Angabe: $1" ;;
    esac
done

[ -f Cargo.toml ] || fail "Cargo.toml fehlt (aus dem Projektwurzelverzeichnis aufrufen)"
lizenz=$(awk -F'"' '/^\[workspace\.package\]/ { drin = 1 } drin && /^license *=/ { print $2; exit }' Cargo.toml)
[ -n "$lizenz" ] || fail "Keine Lizenz in Cargo.toml ([workspace.package]) gefunden"

if [ -z "$revision" ]; then
    revision=${INFVR_BUILD_COMMIT:-}
    [ -n "$revision" ] || revision=$(git rev-parse --short HEAD 2>/dev/null || true)
fi
[ -n "$revision" ] || revision='nicht ermittelbar'
[ -n "$zeit" ] || zeit=$(date -u +%Y-%m-%dT%H:%M:%SZ)

archiv_name="infvr-server-x86_64-linux.tar.gz"
groesse='' sha256=''
if [ -n "$archiv" ]; then
    [ -f "$archiv" ] || fail "Archiv fehlt: $archiv"
    archiv_name=$(basename "$archiv")
    groesse=$(stat -c %s "$archiv")
    [ -n "$groesse" ] || fail "Größe des Archivs $archiv ließ sich nicht lesen"
    sha256=$(sha256sum "$archiv" | awk '{ print $1 }')
    [ -n "$sha256" ] || fail "Prüfsumme des Archivs $archiv ließ sich nicht berechnen"
fi

# Abschnitt der Version aus CHANGELOG.md, bis zum nächsten Versionsabschnitt.
aenderungen=''
if [ -f CHANGELOG.md ]; then
    aenderungen=$(awk -v v="$version" '
        /^## \[/ { if (in_section) exit; if (index($0, "## [" v "]") == 1) in_section = 1; next }
        in_section && !begonnen && /^$/ { next }
        in_section { begonnen = 1; print }
    ' CHANGELOG.md)
fi

mkdir -p "$(dirname "$ziel")" || fail "Zielordner für $ziel ließ sich nicht anlegen"
{
    printf '# InfVR %s — Server-Modus für Linux (x86_64)\n\n' "$version"
    printf -- '- **Version:** %s\n' "$version"
    printf -- '- **Bau-Revision:** %s\n' "$revision"
    printf -- '- **Erstellt:** %s (UTC)\n' "$zeit"
    printf -- '- **Plattform:** Linux, x86_64\n'
    printf -- '- **Lizenz:** %s\n' "$lizenz"
    printf -- '- **Quelle:** https://github.com/31erGER/InfVR\n'
    printf -- '- **Archiv:** %s\n' "$archiv_name"
    if [ -n "$groesse" ]; then
        printf -- '- **Archivgröße:** %s Byte (%s MB)\n' "$groesse" "$(awk -v b="$groesse" 'BEGIN { printf "%.1f", b / 1000000 }')"
        printf -- '- **SHA-256 des Archivs:** %s\n' "$sha256"
    fi
    printf '\n## Inhalt\n\n'
    printf -- '- `infvr-server` — Dienst und Oberfläche in einem Programm (Server-Modus).\n'
    printf -- '- `infvr-ctl` — Befehlsprogramm für den laufenden Dienst.\n'
    printf -- '- `LIZENZ` — Lizenzangabe.\n'
    printf -- '- `RELEASE-%s.md` — diese Notiz.\n' "$version"
    printf -- '- Leere Ordner `konfiguration/`, `daten/`, `zwischenspeicher/` und `protokolle/` — der Programmordner hält alles im eigenen Verzeichnis.\n'
    printf '\n## Start\n\n'
    printf '    tar -xzf %s\n' "$archiv_name"
    printf '    ./infvr-server/infvr-server\n\n'
    printf 'Danach die angezeigte Adresse (Vorgabe http://127.0.0.1:8787) im Browser öffnen.\n'
    printf '\n## Prüfung\n\n'
    printf 'Auf frischen Debian 13 und Ubuntu 24.04 ohne weitere Pakete außer den Systembibliotheken geprüft mit `tools/server-archiv.sh` (ohne Argument).\n'
    printf '\n## Änderungen\n\n'
    if [ -n "$aenderungen" ]; then
        printf '%s\n' "$aenderungen"
    else
        printf 'Kein Abschnitt `## [%s]` in CHANGELOG.md gefunden.\n' "$version"
    fi
} >"$ziel" || fail "Notiz $ziel ließ sich nicht schreiben"