# Prüft, dass jedes Akzeptanzkriterium der umgesetzten Phasen einen automatisierten Test
# oder eine automatisierte Prüfung mit seiner Kennung hat (DEV-003/AK1).
#
# Aufruf:  pwsh tools/check-ak.ps1 [-Phase 1]
#   Betrachtet alle Requirements aus req/18 mit Phase <= -Phase (ohne zurückgestellte).
#   Kennungen werden in crates/, tools/, container/ und Cargo.toml gesucht, z. B.
#   "PROC-003/AK4" oder "PROC-008/AK2, AK4".
#   Bewusste Lücken stehen mit Begründung in tools/ak-luecken.txt ("ID/AKn  Begründung").
# Exit-Code 1, wenn ein Kriterium weder getestet noch als Lücke begründet ist.
param([int]$Phase = 1)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot

# --- Requirements und ihre AKs ---------------------------------------------
$wanted  = [ordered]@{}
$current = $null
foreach ($line in Get-Content -LiteralPath (Join-Path $root 'req/18-zielprodukt-engine-launcher.md') -Encoding utf8) {
    if ($line -match '^### ([A-Z]+-\d{3}) — ') { $current = @{ Id = $Matches[1]; Phase = $null; Status = $null; Aks = @() }; continue }
    if ($line -match '^#{1,2} ') { $current = $null; continue }
    if ($null -eq $current) { continue }
    if ($line -match '\*\*Phase:\*\*\s+(\d+)')   { $current.Phase  = [int]$Matches[1] }
    if ($line -match '\*\*Status:\*\*\s+(\S+)')  { $current.Status = $Matches[1] }
    if ($line -match '^\s+- AK(\d+):') {
        $current.Aks += [int]$Matches[1]
        if ($current.Phase -and $current.Phase -le $Phase -and $current.Status -notin 'zurückgestellt', 'verworfen') {
            $wanted["$($current.Id)/AK$($Matches[1])"] = $true
        }
    }
}

# --- Kennungen in Tests und Prüfungen --------------------------------------
$covered = @{}
$files = @(Get-ChildItem -Path (Join-Path $root 'crates'), (Join-Path $root 'tools'), (Join-Path $root 'container') -Recurse -File |
           Where-Object { $_.Extension -in '.rs', '.sh', '.ps1', '.toml', '.Dockerfile' -and $_.Name -ne 'check-ak.ps1' -and $_.Name -ne 'ak-luecken.txt' })
$files += Get-Item (Join-Path $root 'Cargo.toml')
# Tests der Oberfläche
$files += @(Get-ChildItem -Path (Join-Path $root 'frontend/src') -Recurse -File -Filter '*.test.ts' -ErrorAction SilentlyContinue)
$pattern = '([A-Z]+-\d{3})/AK(\d+)((?:\s*(?:,|und)\s*AK\d+)*)'
foreach ($f in $files) {
    $text = Get-Content -LiteralPath $f.FullName -Raw -Encoding utf8
    # In Rust zählt nur Testcode: Dateien unter tests/ oder alles ab #[cfg(test)].
    if ($f.Extension -eq '.rs' -and $f.FullName -notmatch '[\\/]tests[\\/]') {
        $at = $text.IndexOf('#[cfg(test)]')
        $text = if ($at -ge 0) { $text.Substring($at) } else { '' }
    }
    foreach ($m in [regex]::Matches($text, $pattern)) {
        $id = $m.Groups[1].Value
        $covered["$id/AK$($m.Groups[2].Value)"] = $true
        foreach ($more in [regex]::Matches($m.Groups[3].Value, 'AK(\d+)')) { $covered["$id/AK$($more.Groups[1].Value)"] = $true }
    }
}

# --- Begründete Lücken -------------------------------------------------------
$gaps = @{}
$gapFile = Join-Path $PSScriptRoot 'ak-luecken.txt'
if (Test-Path $gapFile) {
    foreach ($line in Get-Content -LiteralPath $gapFile -Encoding utf8) {
        if ($line -match '^\s*([A-Z]+-\d{3}/AK\d+)\s+(\S.*)$') { $gaps[$Matches[1]] = $Matches[2] }
    }
}

$missing = @($wanted.Keys | Where-Object { -not $covered.ContainsKey($_) -and -not $gaps.ContainsKey($_) })
$stale   = @($gaps.Keys | Where-Object { $covered.ContainsKey($_) } | Sort-Object)
$open    = @($wanted.Keys | Where-Object { -not $covered.ContainsKey($_) -and $gaps.ContainsKey($_) })

if ($missing.Count -gt 0) {
    Write-Host "FEHLER: $($missing.Count) Akzeptanzkriterien bis Phase $Phase ohne Test und ohne begründete Lücke:"
    $missing | ForEach-Object { Write-Host "  $_" }
    exit 1
}
$testedCount = $wanted.Count - $open.Count
Write-Host "OK: Phase <= ${Phase}: $testedCount von $($wanted.Count) Akzeptanzkriterien mit Test, $($open.Count) begründete Lücken (tools/ak-luecken.txt)"
if ($stale.Count -gt 0) { Write-Host "Hinweis: inzwischen getestet, aus ak-luecken.txt entfernen: $($stale -join ', ')" }
