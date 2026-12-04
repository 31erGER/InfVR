# Prüft die Requirement-Dateien und erzeugt req/index.md.
# Aufruf:  pwsh req/_tools/build-index.ps1
# Exit-Code 1, wenn eine Prüfung fehlschlägt (doppelte IDs, fehlende Pflichtfelder, tote Verweise).

$ErrorActionPreference = 'Stop'
$reqDir = Split-Path -Parent $PSScriptRoot
$files  = Get-ChildItem -Path $reqDir -Filter '*.md' |
          Where-Object { $_.Name -match '^\d\d-' -and $_.Name -notmatch '^00-' } |
          Sort-Object Name

$reqs     = [System.Collections.Generic.List[object]]::new()
$problems = [System.Collections.Generic.List[string]]::new()

foreach ($file in $files) {
    $lines   = Get-Content -LiteralPath $file.FullName -Encoding utf8
    $current = $null
    foreach ($line in $lines) {
        if ($line -match '^### ([A-Z]+-\d{3}) — (.+)$') {
            $current = [pscustomobject]@{
                Id = $Matches[1]; Title = $Matches[2]; File = $file.Name
                Priority = $null; Engine = $null; Status = $null; Phase = $null
                HasStatement = $false; AkCount = 0; HasSource = $false; Refs = @()
            }
            $reqs.Add($current)
            continue
        }
        if ($line -match '^#{1,2} ') { $current = $null; continue }
        if ($null -eq $current) { continue }

        if ($line -match '\*\*Priorität:\*\*\s+(\S+)')            { $current.Priority = $Matches[1] }
        if ($line -match '\*\*Engine-Bezug:\*\*\s+(.+?)\s+·')     { $current.Engine   = $Matches[1] }
        if ($line -match '\*\*Status:\*\*\s+(\S+)')               { $current.Status   = $Matches[1] }
        if ($line -match '\*\*Phase:\*\*\s+(\d+)')                { $current.Phase    = $Matches[1] }
        if ($line -match '^- \*\*Anforderung:\*\*\s+\S')          { $current.HasStatement = $true }
        if ($line -match '^\s+- AK\d+:')                          { $current.AkCount++ }
        if ($line -match '^- \*\*Quelle:\*\*\s+\S')               { $current.HasSource = $true }
        if ($line -match '^- \*\*Abhängigkeiten:\*\*\s+(.+)$') {
            $current.Refs = [regex]::Matches($Matches[1], '[A-Z]+-\d{3}') | ForEach-Object Value
        }
    }
}

# --- Prüfungen -------------------------------------------------------------
$byId = @{}
foreach ($r in $reqs) {
    if ($byId.ContainsKey($r.Id)) { $problems.Add("Doppelte ID $($r.Id) in $($r.File) und $($byId[$r.Id].File)") }
    else { $byId[$r.Id] = $r }
}
$prefixes = $reqs | ForEach-Object { ($_.Id -split '-')[0] } | Sort-Object -Unique

foreach ($r in $reqs) {
    if ($r.Priority -notin 'MUSS', 'SOLL', 'KANN') { $problems.Add("$($r.Id): Priorität fehlt oder ungültig ('$($r.Priority)')") }
    if (-not $r.Engine)        { $problems.Add("$($r.Id): Engine-Bezug fehlt") }
    if (-not $r.Status)        { $problems.Add("$($r.Id): Status fehlt") }
    if (-not $r.HasStatement)  { $problems.Add("$($r.Id): Anforderungssatz fehlt") }
    if ($r.AkCount -lt 1)      { $problems.Add("$($r.Id): kein Akzeptanzkriterium") }
    if (-not $r.HasSource)     { $problems.Add("$($r.Id): Quelle fehlt") }
    foreach ($ref in $r.Refs) {
        if (-not $byId.ContainsKey($ref)) { $problems.Add("$($r.Id): Abhängigkeit $ref existiert nicht") }
    }
}

# Verweise im Fließtext (alle Dateien inkl. README und 00)
$pattern = '\b(' + ($prefixes -join '|') + ')-\d{3}\b'
foreach ($file in Get-ChildItem -Path $reqDir -Filter '*.md' | Where-Object Name -ne 'index.md') {
    $text = Get-Content -LiteralPath $file.FullName -Raw -Encoding utf8
    foreach ($m in [regex]::Matches($text, $pattern)) {
        if (-not $byId.ContainsKey($m.Value)) { $problems.Add("$($file.Name): Verweis auf unbekannte ID $($m.Value)") }
    }
}

# --- Index schreiben -------------------------------------------------------
$sb = [System.Text.StringBuilder]::new()
[void]$sb.AppendLine('# Index aller Requirements')
[void]$sb.AppendLine()
[void]$sb.AppendLine('Erzeugt von `_tools/build-index.ps1` — nicht von Hand bearbeiten.')
[void]$sb.AppendLine()
[void]$sb.AppendLine('## Übersicht')
[void]$sb.AppendLine()
[void]$sb.AppendLine('| Datei | Präfixe | MUSS | SOLL | KANN | Summe |')
[void]$sb.AppendLine('|---|---|---:|---:|---:|---:|')
foreach ($g in $reqs | Group-Object File) {
    $p = ($g.Group | ForEach-Object { ($_.Id -split '-')[0] } | Select-Object -Unique) -join ', '
    $m = @($g.Group | Where-Object Priority -eq 'MUSS').Count
    $s = @($g.Group | Where-Object Priority -eq 'SOLL').Count
    $k = @($g.Group | Where-Object Priority -eq 'KANN').Count
    [void]$sb.AppendLine("| [$($g.Name)]($($g.Name)) | $p | $m | $s | $k | $($g.Count) |")
}
$m = @($reqs | Where-Object Priority -eq 'MUSS').Count
$s = @($reqs | Where-Object Priority -eq 'SOLL').Count
$k = @($reqs | Where-Object Priority -eq 'KANN').Count
[void]$sb.AppendLine("| **Gesamt** | | **$m** | **$s** | **$k** | **$($reqs.Count)** |")
[void]$sb.AppendLine()
$engineBound = @($reqs | Where-Object { $_.Engine -ne 'neutral' }).Count
[void]$sb.AppendLine("Engine-gebunden (Engine-Bezug ungleich ``neutral``): **$engineBound** von $($reqs.Count).")
[void]$sb.AppendLine()
$phased = @($reqs | Where-Object { $_.Phase -and $_.Status -notin 'verworfen', 'zurückgestellt' })
if ($phased.Count -gt 0) {
    [void]$sb.AppendLine('## Zielprodukt nach Phase')
    [void]$sb.AppendLine()
    [void]$sb.AppendLine('Nur Requirements mit Phase (Datei 18), ohne verworfene und zurückgestellte.')
    [void]$sb.AppendLine()
    [void]$sb.AppendLine('| Phase | MUSS | SOLL | KANN | Summe | IDs |')
    [void]$sb.AppendLine('|---|---:|---:|---:|---:|---|')
    foreach ($g in $phased | Group-Object Phase | Sort-Object Name) {
        $pm = @($g.Group | Where-Object Priority -eq 'MUSS').Count
        $ps = @($g.Group | Where-Object Priority -eq 'SOLL').Count
        $pk = @($g.Group | Where-Object Priority -eq 'KANN').Count
        [void]$sb.AppendLine("| $($g.Name) | $pm | $ps | $pk | $($g.Count) | $(($g.Group.Id) -join ', ') |")
    }
    [void]$sb.AppendLine()
}
[void]$sb.AppendLine('## Alle Requirements')
[void]$sb.AppendLine()
[void]$sb.AppendLine('| ID | Titel | Priorität | Phase | Engine-Bezug | Status | AKs | Datei |')
[void]$sb.AppendLine('|---|---|---|:-:|---|---|---:|---|')
foreach ($r in $reqs) {
    $ph = if ($r.Phase) { $r.Phase } else { '–' }
    [void]$sb.AppendLine("| $($r.Id) | $($r.Title) | $($r.Priority) | $ph | $($r.Engine) | $($r.Status) | $($r.AkCount) | [$($r.File)]($($r.File)) |")
}
Set-Content -LiteralPath (Join-Path $reqDir 'index.md') -Value $sb.ToString().TrimEnd() -Encoding utf8

# --- Ergebnis --------------------------------------------------------------
"{0} Requirements in {1} Dateien  (MUSS {2} / SOLL {3} / KANN {4}), {5} Akzeptanzkriterien" -f `
    $reqs.Count, $files.Count, $m, $s, $k, ($reqs | Measure-Object AkCount -Sum).Sum
if ($problems.Count -gt 0) {
    "`n$($problems.Count) Problem(e):"
    $problems | ForEach-Object { "  - $_" }
    exit 1
}
'Keine Probleme gefunden.'
