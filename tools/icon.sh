#!/usr/bin/env bash
# Erzeugt die Symbole der Anwendung aus dem Bild in icon/ (Vorgabe des Auftraggebers,
# 14.12.2026): App-Symbole der Desktop-Pakete in crates/app-tauri/icons, Favicon und Marke
# der Oberfläche in frontend/public. Verwendet wird nur das Zeichen, ohne den Schriftzug, der
# bei 32 px nicht mehr lesbar wäre: auf einer abgerundeten Fläche in der Hintergrundfarbe des
# Bilds, mit weicher Kante zum Rest des Bilds. Die Größen erzeugt `cargo tauri icon` im
# Paket-Image (container/package.Dockerfile).
#
# Aufruf:  tools/icon.sh          Unter Windows: pwsh tools/werkzeug.ps1 icon.sh
# Erfolg: eine Zeile mit der Zahl der geschriebenen Dateien. Fehler: Exit-Code 1.
set -uo pipefail
. "$(dirname "$0")/lib.sh"
werkzeug "$0" "$@"

QUELLE=icon/Gemini_Generated_Image_2wuzmu2wuzmu2wuz.jpeg
[ -f "$QUELLE" ] || fehler "$QUELLE fehlt"
PKG_IMAGE=infvr-package
docker build --quiet -t "$PKG_IMAGE" -f container/package.Dockerfile container >"$log" 2>&1 \
    || fehler "Paket-Image ließ sich nicht bauen"

# Lage im Bild (2048 × 2048 px, gemessen am 14.12.2026): Zeichen x 644–1400, y 548–1128,
# Schriftzug ab y 1240; Hintergrund #0c1321. Das Zeichen wird auf 78 % verkleinert und auf
# die Mitte der Fläche (1024 px, Rand 64 px) gesetzt; die Maske blendet den Schriftzug aus.
docker run --rm -i -v "$SRC:/work/src" -w /work/src "$PKG_IMAGE" bash -s "$QUELLE" >"$log" 2>&1 <<'EOF' \
    || fehler "Symbole ließen sich nicht erzeugen"
set -euo pipefail
tmp=$(mktemp -d)
{
    cat <<'SVG'
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">
<defs>
<clipPath id="r"><rect x="64" y="64" width="896" height="896" rx="192"/></clipPath>
<filter id="weich" x="-10%" y="-10%" width="120%" height="120%"><feGaussianBlur stdDeviation="10"/></filter>
<mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="1024" height="1024"><rect x="150" y="215" width="724" height="565" fill="#fff" filter="url(#weich)"/></mask>
</defs>
<g clip-path="url(#r)">
<rect x="64" y="64" width="896" height="896" fill="#0c1321"/>
SVG
    printf '<image href="data:image/jpeg;base64,'
    base64 -w0 "$1"
    printf '" x="-285.2" y="-141.6" width="1597.4" height="1597.4" mask="url(#m)"/>\n'
    cat <<'SVG'
</g>
<rect x="70" y="70" width="884" height="884" rx="186" fill="none" stroke="#24304a" stroke-width="12"/>
</svg>
SVG
} >"$tmp/icon.svg"
cargo tauri icon "$tmp/icon.svg" -o "$tmp/out"
for f in 32x32.png 64x64.png 128x128.png 128x128@2x.png icon.png; do
    cp "$tmp/out/$f" crates/app-tauri/icons/
done
cp "$tmp/out/64x64.png" frontend/public/favicon.png
cp "$tmp/out/128x128.png" frontend/public/marke.png
EOF
uebergib crates/app-tauri/icons frontend/public
echo "OK: 7 Symbole aus $QUELLE geschrieben (crates/app-tauri/icons, frontend/public)"
