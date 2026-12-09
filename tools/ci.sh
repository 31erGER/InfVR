#!/usr/bin/env bash
# Gesamtprüfung innerhalb der Container-Umgebung Stufe 1 (DEV-005/AK1).
# Erfolg: knappe Zusammenfassung. Fehler: nur die nötige Ausgabe, Exit-Code != 0.
set -uo pipefail
cd "$(dirname "$0")/.."

log=$(mktemp)
fail() {
    echo "FEHLER: $1"
    tail -n "${2:-60}" "$log"
    exit 1
}
now() { date +%s%N; }
secs() { awk -v a="$1" -v b="$2" 'BEGIN {printf "%.1f", (b-a)/1e9}'; }
count() { grep -Eo "[0-9]+ $1" "$log" | awk '{s+=$1} END {print s+0}'; }

cargo fmt --all --check >"$log" 2>&1 || fail "Formatierung (cargo fmt --all)" 40

# RES-005/AK3: Clippy verbietet unwrap, expect, panic, unreachable, todo, unimplemented
# und ungeprüften Indexzugriff in allen Produktionspfaden (Cargo.toml, [workspace.lints]).
cargo clippy --workspace --all-targets --quiet -- -D warnings >"$log" 2>&1 \
    || fail "Clippy (RES-005/AK3 und Warnungen)" 80

# DEV-003/AK5: Die Kernlogik hängt weder von Betriebssystem noch von Ein-/Ausgabe ab.
cargo tree -p infvr-core -e normal --prefix none >"$log" 2>&1 || fail "cargo tree" 20
if grep -Eq '^(libc|nix|tokio|getrandom|mio|socket2) ' "$log"; then
    fail "infvr-core hängt von Betriebssystem-Paketen ab (DEV-003/AK5)" 40
fi
if grep -REn 'std::(fs|net|process|thread|env)\b|std::io::std(in|out|err)|SystemTime|Instant' crates/core/src >"$log"; then
    fail "infvr-core nutzt Ein-/Ausgabe oder Systemzeit (DEV-003/AK5)" 20
fi

# ENG-001/AK1: Abhängigkeiten enthalten keine Engine und keine Engine-Bibliothek.
if grep -Eiq '^name = "(vllm|radiance|torch|llama[-_]cpp)[^"]*"' Cargo.lock \
    || grep -Eiq '"node_modules/(vllm|radiance|torch)' frontend/package-lock.json 2>/dev/null; then
    fail "Engine-Paket unter den Abhängigkeiten (ENG-001/AK1)" 5
fi

# ENG-014/AK8, MDL-015/AK3, MDL-007/AK3: Netzverbindungen veranlasst das Produkt nur beim Bezug, und zwar über die
# Programme des Rezepts (z. B. uv), nicht über eigenen Code. Eigene Verbindungen gibt es nur
# zum lokalen Server (Bereitschaft, Smoke-Test), im Entwicklungsserver und in der
# simulierten Engine; jede weitere Fundstelle ist zu prüfen und hier zu begründen.
# Der Modell-Endpunkt (GW-001, GW-014/AK3) lauscht an der Loopback-Adresse und verbindet sich
# nur mit dem Port der laufenden Engine.
allowed='crates/adapters/src/(health|smoke)\.rs|crates/dev-server/src/|crates/mock-engine/src/|crates/daemon/src/app/gateway\.rs'
if grep -rlE 'TcpStream|TcpListener|UdpSocket|ToSocketAddrs|reqwest|ureq|hyper::' crates/*/src \
    | grep -vE "^($allowed)" >"$log"; then
    fail "Netzwerkzugriff außerhalb der erlaubten Stellen (ENG-014/AK8)" 10
fi

# DIST-004/AK1: Kernlogik, Adapter, Entwicklungsserver und Anwendungshülle sind
# Rust-Pakete eines gemeinsamen Arbeitsbereichs.
members=$(cargo metadata --no-deps --format-version 1 2>"$log" | grep -o '"name":"infvr-[a-z-]*"' | sort -u)
for m in infvr-core infvr-adapters infvr-dev-server infvr-app; do
    grep -q "\"$m\"" <<<"$members" || fail "Paket $m fehlt im Arbeitsbereich (DIST-004/AK1)" 5
done

cargo build --workspace --bins --quiet >"$log" 2>&1 || fail "Build" 60

# DEV-002/AK3: Schnittstellentypen der Oberfläche aus den Rust-Typen. Frisch erzeugen und
# mit dem eingecheckten Stand vergleichen; die Typprüfung der Oberfläche (tools/test-
# container.ps1) prüft danach, ob die Oberfläche dazu passt.
generated=frontend/src/lib/generated
# Zwei exportierte Typen gleichen Namens überschreiben einander je nach Reihenfolge.
duplicates=$(grep -rh -A4 '#\[ts(export)\]' crates --include=*.rs \
    | grep -oE 'pub (struct|enum) [A-Za-z0-9_]+' | awk '{print $3}' | sort | uniq -d)
if [ -n "$duplicates" ]; then
    echo "$duplicates" >"$log"
    fail "Schnittstellentypen mit gleichem Namen (DEV-002/AK3): umbenennen" 10
fi
before=$(mktemp -d)
cp -r "$generated/." "$before/" 2>/dev/null
rm -rf "$generated"
# Einfädig: Typen mit gemeinsamen Abhängigkeiten schreiben sonst dieselbe Datei gleichzeitig,
# was auf dem eingebundenen Laufwerk eines Windows-Rechners mit EINVAL scheitert.
cargo test --workspace --quiet export_bindings -- --test-threads=1 >"$log" 2>&1 \
    || fail "Erzeugen der Schnittstellentypen" 40
if ! diff -r "$before" "$generated" >"$log" 2>&1; then
    fail "Schnittstellentypen veraltet (DEV-002/AK3): neu erzeugt in $generated – Änderungen prüfen und übernehmen" 30
fi

# Alle weiteren Testläufe erzeugen die Typen erneut; sie schreiben in ein eigenes Verzeichnis,
# damit sie den geprüften Stand nicht anfassen (die Umgebung geht [env] in .cargo vor).
export TS_RS_EXPORT_DIR="$(mktemp -d)"

# DEV-003/AK4: Tests der Kernlogik und der Adapter ohne GPU, Python und Engine in unter 10 s.
cargo test -p infvr-core -p infvr-adapters --no-run --quiet >"$log" 2>&1 || fail "Build der Tests" 60
t0=$(now)
cargo test -p infvr-core -p infvr-adapters --quiet >"$log" 2>&1 || fail "Tests Kernlogik/Adapter" 80
t1=$(now)
core_passed=$(count passed)
core_secs=$(secs "$t0" "$t1")
awk -v s="$core_secs" 'BEGIN {exit !(s < 10)}' \
    || fail "Kern- und Adaptertests brauchen ${core_secs} s, erlaubt sind < 10 s (DEV-003/AK4)" 5

t0=$(now)
cargo test --workspace --exclude infvr-core --exclude infvr-adapters --quiet >"$log" 2>&1 \
    || fail "Tests Hintergrunddienst" 80
t1=$(now)
rest_passed=$(count passed)
ignored=$(count ignored)

printf 'OK: fmt, clippy, Kernlogik ohne OS-Abhängigkeit, build; Tests: %s Kern/Adapter (%s s), %s Dienst (%s s), %s ignoriert\n' \
    "$core_passed" "$core_secs" "$rest_passed" "$(secs "$t0" "$t1")" "$ignored"
