# Prüft die Entscheidungen in decisions/ und erzeugt decisions/index.md (DEV-008/AK2).
# DEV-008/AK1: Nummer, Titel, Datum, Status, „Entschieden von“, „Betrifft“ und die Abschnitte
# Anlass, Entscheidung, Begründung, Verworfene Alternativen, Folgen sind Pflicht.
# DEV-008/AK3: Eine überholte Entscheidung trägt den Status „ersetzt durch E-NNN“; der Verweis
# muss auf eine vorhandene Entscheidung zeigen.
#
# Aufruf:  pwsh decisions/_tools/build-index.ps1
# Erfolg:  eine Zeile. Fehler: je Befund eine Zeile, Exit-Code 1.

$ErrorActionPreference = 'Stop'
$dir = Split-Path -Parent $PSScriptRoot
$sections = 'Anlass', 'Entscheidung', 'Begründung', 'Verworfene Alternativen', 'Folgen'
$problems = [System.Collections.Generic.List[string]]::new()
$rows = [System.Collections.Generic.List[object]]::new()

$files = Get-ChildItem -Path $dir -Filter '*.md' | Where-Object { $_.Name -notin 'README.md', 'index.md' } | Sort-Object Name
foreach ($file in $files) {
    if ($file.Name -notmatch '^(\d{3})-[a-z0-9-]+\.md$') {
        $problems.Add("$($file.Name): Dateiname entspricht nicht NNN-kurztitel.md")
        continue
    }
    $nr = $Matches[1]
    $text = Get-Content -LiteralPath $file.FullName -Raw -Encoding utf8
    $row = [pscustomobject]@{ Id = "E-$nr"; File = $file.Name; Title = ''; Date = ''; Status = ''; By = ''; Open = $false; Text = $text }

    if ($text -match "(?m)^# E-(\d{3}) — (.+?)\s*$") {
        if ($Matches[1] -ne $nr) { $problems.Add("$($file.Name): Überschrift nennt E-$($Matches[1]), Dateiname $nr") }
        $row.Title = $Matches[2]
    } else { $problems.Add("$($file.Name): Überschrift '# E-NNN — Titel' fehlt") }

    if ($text -match '(?m)^- \*\*Datum:\*\* (\d{2}\.\d{2}\.\d{4})\s*$') { $row.Date = $Matches[1] }
    else { $problems.Add("$($file.Name): Datum fehlt oder nicht TT.MM.JJJJ") }

    if ($text -match '(?m)^- \*\*Status:\*\* (.+?)\s*$') {
        $row.Status = $Matches[1]
        if ($row.Status -notmatch '^(vorgeschlagen|angenommen|verworfen|ersetzt durch E-\d{3})$') {
            $problems.Add("$($file.Name): Status ungültig ('$($row.Status)')")
        }
    } else { $problems.Add("$($file.Name): Status fehlt") }

    if ($text -match '(?m)^- \*\*Entschieden von:\*\* (\S.*?)\s*$') { $row.By = $Matches[1] }
    else { $problems.Add("$($file.Name): 'Entschieden von' fehlt") }

    if ($text -notmatch '(?m)^- \*\*Betrifft:\*\* \S') { $problems.Add("$($file.Name): 'Betrifft' fehlt") }

    foreach ($s in $sections) {
        if ($text -notmatch "(?m)^## $([regex]::Escape($s))\s*\r?\n+\S") { $problems.Add("$($file.Name): Abschnitt '$s' fehlt oder ist leer") }
    }
    $row.Open = $text -match '(?m)^## Offen\s*\r?\n+\S'
    $rows.Add($row)
}

foreach ($g in $rows | Group-Object Id | Where-Object Count -gt 1) { $problems.Add("Doppelte Nummer $($g.Name)") }
$known = $rows | ForEach-Object Id
foreach ($row in $rows) {
    foreach ($m in [regex]::Matches($row.Text, '\bE-\d{3}\b')) {
        if ($m.Value -notin $known) { $problems.Add("$($row.File): Verweis auf unbekannte Entscheidung $($m.Value)") }
    }
}

if ($problems.Count -gt 0) {
    $problems | Sort-Object -Unique | ForEach-Object { Write-Host "FEHLER: $_" }
    exit 1
}

$sb = [System.Text.StringBuilder]::new()
[void]$sb.Append("# Index der Entscheidungen`n`n")
[void]$sb.Append("Erzeugt von ``_tools/build-index.ps1`` — nicht von Hand bearbeiten. Regeln und Vorlage: [README](README.md).`n`n")
[void]$sb.Append("| Nr. | Titel | Datum | Status | Entschieden von | Offen |`n|---|---|---|---|---|---|`n")
foreach ($row in $rows) {
    $open = if ($row.Open) { 'ja' } else { '–' }
    [void]$sb.Append("| [$($row.Id)]($($row.File)) | $($row.Title) | $($row.Date) | $($row.Status) | $($row.By) | $open |`n")
}
$proposed = @($rows | Where-Object Status -eq 'vorgeschlagen')
if ($proposed.Count -gt 0) {
    [void]$sb.Append("`n## Bestätigung des Auftraggebers offen`n`n")
    foreach ($row in $proposed) { [void]$sb.Append("- [$($row.Id)]($($row.File)) — $($row.Title)`n") }
}
[System.IO.File]::WriteAllText((Join-Path $dir 'index.md'), $sb.ToString(), [System.Text.UTF8Encoding]::new($false))

$openCount = @($rows | Where-Object Open).Count
Write-Host "OK: $($rows.Count) Entscheidungen, davon $($proposed.Count) vorgeschlagen, $openCount mit offenen Einzelheiten; decisions/index.md geschrieben"
