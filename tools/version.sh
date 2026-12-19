#!/usr/bin/env bash
# Versionsführung von InfVR (DIST-022/AK1): liest, prüft und erhöht die Projektversion
# einheitlich in Cargo.toml, Cargo.lock, crates/app-tauri/tauri.conf.json,
# frontend/package.json und frontend/package-lock.json.
#
# Aufruf:
#   tools/version.sh                zeigt die aktuelle Version (samt Git-Kurz-Commit)
#   tools/version.sh show           wie oben
#   tools/version.sh check          prüft, ob alle Paketdateien dieselbe Version tragen
#   tools/version.sh patch|minor|major|<X.Y.Z>
#                                   setzt die neue Version in allen Dateien zugleich
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1

fail() { echo "FEHLER: $1" >&2; exit 1; }

read_cargo() {
    awk -F'"' '/^\[workspace\.package\]/ { drin = 1 } drin && /^version *=/ { print $2; exit }' Cargo.toml
}

read_json_top() {
    awk -F'"' '/"version" *:/ { print $4; exit }' "$1"
}

read_lock_root_pkg() {
    awk -F'"' '/^    "": \{/ { drin = 1 } drin && /"version" *:/ { print $4; exit }' frontend/package-lock.json
}

read_cargo_lock_versions() {
    awk '
        /^name = "(infvr-(adapters|app|core|daemon|dev-server)|mock-engine)"$/ {
            pkg = $3; gsub(/"/, "", pkg); next
        }
        pkg != "" && /^version = / {
            v = $3; gsub(/"/, "", v); print pkg "=" v; pkg = ""
        }
    ' Cargo.lock
}

valid_semver() {
    [[ "$1" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
}

check_all() {
    local v tauri pkg lock_top lock_root
    v=$(read_cargo)
    valid_semver "$v" || fail "DIST-022/AK1: ungültige Version in Cargo.toml: $v"
    tauri=$(read_json_top crates/app-tauri/tauri.conf.json)
    pkg=$(read_json_top frontend/package.json)
    lock_top=$(read_json_top frontend/package-lock.json)
    lock_root=$(read_lock_root_pkg)
    [ "$tauri" = "$v" ] || fail "DIST-022/AK1: crates/app-tauri/tauri.conf.json hat $tauri statt $v"
    [ "$pkg" = "$v" ] || fail "DIST-022/AK1: frontend/package.json hat $pkg statt $v"
    [ "$lock_top" = "$v" ] || fail "DIST-022/AK1: frontend/package-lock.json (Kopf) hat $lock_top statt $v"
    [ "$lock_root" = "$v" ] || fail "DIST-022/AK1: frontend/package-lock.json (packages[\"\") hat $lock_root statt $v"
    local entry pkg_name pkg_ver
    while IFS= read -r entry; do
        [ -n "$entry" ] || continue
        pkg_name=${entry%%=*}
        pkg_ver=${entry#*=}
        [ "$pkg_ver" = "$v" ] || fail "DIST-022/AK1: Cargo.lock ($pkg_name) hat $pkg_ver statt $v"
    done < <(read_cargo_lock_versions)
    echo "OK: Version $v einheitlich in Cargo.toml, Cargo.lock, tauri.conf.json, package.json und package-lock.json (DIST-022/AK1)"
}

bump_semver() {
    local cur=$1 kind=$2 maj min pat
    IFS='.' read -r maj min pat <<<"$cur"
    case "$kind" in
        major) printf '%d.0.0\n' "$((maj + 1))" ;;
        minor) printf '%d.%d.0\n' "$maj" "$((min + 1))" ;;
        patch) printf '%d.%d.%d\n' "$maj" "$min" "$((pat + 1))" ;;
        *) printf '%s\n' "$kind" ;;
    esac
}

set_version() {
    local target=$1 tmp
    valid_semver "$target" || fail "Erwartet X.Y.Z, patch, minor oder major; erhalten: $target"

    # 1. Cargo.toml ([workspace.package])
    tmp=$(mktemp)
    awk -v v="$target" '
        /^\[workspace\.package\]/ { drin = 1 }
        drin && /^version *=/ { sub(/"[^"]*"/, "\"" v "\""); drin = 0 }
        { print }
    ' Cargo.toml >"$tmp" && mv "$tmp" Cargo.toml

    # 2. Cargo.lock (Arbeitsbereichs-Pakete)
    tmp=$(mktemp)
    awk -v v="$target" '
        /^name = "(infvr-(adapters|app|core|daemon|dev-server)|mock-engine)"$/ { hit = 1; print; next }
        hit && /^version = / { sub(/"[^"]*"/, "\"" v "\""); hit = 0; print; next }
        { hit = 0; print }
    ' Cargo.lock >"$tmp" && mv "$tmp" Cargo.lock

    # 3. crates/app-tauri/tauri.conf.json (erste "version"-Zeile)
    tmp=$(mktemp)
    awk -v v="$target" '
        !done && /"version" *:/ { sub(/"version" *: *"[^"]*"/, "\"version\": \"" v "\""); done = 1 }
        { print }
    ' crates/app-tauri/tauri.conf.json >"$tmp" && mv "$tmp" crates/app-tauri/tauri.conf.json

    # 4. frontend/package.json (erste "version"-Zeile)
    tmp=$(mktemp)
    awk -v v="$target" '
        !done && /"version" *:/ { sub(/"version" *: *"[^"]*"/, "\"version\": \"" v "\""); done = 1 }
        { print }
    ' frontend/package.json >"$tmp" && mv "$tmp" frontend/package.json

    # 5. frontend/package-lock.json (Kopf und packages[""])
    tmp=$(mktemp)
    awk -v v="$target" '
        !top && /^  "version" *:/ { sub(/"[^"]*",$/, "\"" v "\","); top = 1 }
        /^    "": \{/ { inroot = 1 }
        inroot && /^      "version" *:/ { sub(/"[^"]*",$/, "\"" v "\","); inroot = 0 }
        { print }
    ' frontend/package-lock.json >"$tmp" && mv "$tmp" frontend/package-lock.json

    check_all
}

show_version() {
    local v commit
    v=$(read_cargo)
    commit=$(git rev-parse --short HEAD 2>/dev/null || true)
    if [ -n "$commit" ]; then
        echo "$v ($commit)"
    else
        echo "$v"
    fi
}

case "${1:-show}" in
    show) show_version ;;
    check) check_all ;;
    patch|minor|major)
        cur=$(read_cargo)
        valid_semver "$cur" || fail "ungültige aktuelle Version: $cur"
        set_version "$(bump_semver "$cur" "$1")"
        ;;
    [0-9]*)
        set_version "$1"
        ;;
    *)
        echo "Aufruf: tools/version.sh [show | check | patch | minor | major | <X.Y.Z>]" >&2
        exit 2
        ;;
esac
