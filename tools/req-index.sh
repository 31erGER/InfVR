#!/usr/bin/env bash
# Prüft die Requirements und erzeugt req/index.md (req/_tools/build-index.ps1), ohne dass
# auf dem Rechner PowerShell nötig ist: Das Skript läuft in einem Container.
# Unter Windows: pwsh req/_tools/build-index.ps1
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
exec docker run --rm -v "$PWD:/src" -w /src --user "$(id -u):$(id -g)" -e HOME=/tmp     mcr.microsoft.com/powershell:lts-debian-12 pwsh req/_tools/build-index.ps1 "$@"
