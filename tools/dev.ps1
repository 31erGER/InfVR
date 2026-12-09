# Entwicklungsmodus unter Windows (DEV-001, START-006/AK4): dünner Aufrufer von tools/dev.sh.
# Hier werden nur die Ordner in vollständige Pfade gewandelt, solange sie sichtbar sind.
#
# Aufruf:  pwsh tools/dev.ps1 [-Modelle <ordner>[,<ordner> …]] [-HfCache <ordner>] [--hintergrund | stop]
#   Der Hugging-Face-Cache des Rechners (~/.cache/huggingface) wird ohne Angabe eingehängt,
#   falls vorhanden. Alles Weitere: tools/dev.sh.
[CmdletBinding(PositionalBinding = $false)]  # „stop“ ist ein Befehl, kein Modellordner
param([string[]]$Modelle = @(), [string]$HfCache = '', [Parameter(ValueFromRemainingArguments)][string[]]$Rest = @())
$ordner = @()
foreach ($dir in $Modelle) { $ordner += @('--modelle', (Resolve-Path $dir).Path) }
$vorgabe = Join-Path $HOME '.cache/huggingface'
if (-not $HfCache -and (Test-Path $vorgabe)) { $HfCache = $vorgabe }
if ($HfCache) { $ordner += @('--hf-cache', (Resolve-Path $HfCache).Path) }
& (Join-Path $PSScriptRoot 'werkzeug.ps1') dev.sh @ordner @Rest
exit $LASTEXITCODE
