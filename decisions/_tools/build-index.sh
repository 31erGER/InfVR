#!/usr/bin/env bash
# Prüft die Entscheidungen in decisions/ und erzeugt decisions/index.md (DEV-008/AK2).
# Bash-Gegenstück zu build-index.ps1 (gleiche Prüfungen, gleiches Ausgabeformat),
# damit der Index auch ohne PowerShell erzeugt werden kann.
#
# Aufruf:  bash decisions/_tools/build-index.sh
# Erfolg:  eine Zeile. Fehler: je Befund eine Zeile, Exit-Code 1.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
python3 - <<'PYEOF'
import re, sys
from pathlib import Path

dir = Path('.')
SECTIONS = ['Anlass', 'Entscheidung', 'Begründung', 'Verworfene Alternativen', 'Folgen']
problems, rows = [], []

for f in sorted(p for p in dir.glob('*.md') if p.name not in ('README.md', 'index.md')):
    m = re.match(r'^(\d{3})-[a-z0-9-]+\.md$', f.name)
    if not m:
        problems.append(f"{f.name}: Dateiname entspricht nicht NNN-kurztitel.md")
        continue
    nr = m.group(1)
    text = f.read_text(encoding='utf-8')
    row = {'id': f'E-{nr}', 'file': f.name, 'title': '', 'date': '', 'status': '', 'by': '', 'open': False, 'text': text}

    m = re.search(r'^# E-(\d{3}) — (.+?)\s*$', text, re.M)
    if m:
        if m.group(1) != nr:
            problems.append(f"{f.name}: Überschrift nennt E-{m.group(1)}, Dateiname {nr}")
        row['title'] = m.group(2)
    else:
        problems.append(f"{f.name}: Überschrift '# E-NNN — Titel' fehlt")

    m = re.search(r'^- \*\*Datum:\*\* (\d{2}\.\d{2}\.\d{4})\s*$', text, re.M)
    if m:
        row['date'] = m.group(1)
    else:
        problems.append(f"{f.name}: Datum fehlt oder nicht TT.MM.JJJJ")

    m = re.search(r'^- \*\*Status:\*\* (.+?)\s*$', text, re.M)
    if m:
        row['status'] = m.group(1)
        if not re.match(r'^(vorgeschlagen|angenommen|verworfen|ersetzt durch E-\d{3})$', row['status']):
            problems.append(f"{f.name}: Status ungültig ('{row['status']}')")
    else:
        problems.append(f"{f.name}: Status fehlt")

    m = re.search(r'^- \*\*Entschieden von:\*\* (\S.*?)\s*$', text, re.M)
    if m:
        row['by'] = m.group(1)
    else:
        problems.append(f"{f.name}: 'Entschieden von' fehlt")

    if not re.search(r'^- \*\*Betrifft:\*\* \S', text, re.M):
        problems.append(f"{f.name}: 'Betrifft' fehlt")

    for s in SECTIONS:
        if not re.search(r'^## ' + re.escape(s) + r'\s*\n+\S', text, re.M):
            problems.append(f"{f.name}: Abschnitt '{s}' fehlt oder ist leer")
    row['open'] = bool(re.search(r'^## Offen\s*\n+\S', text, re.M))
    rows.append(row)

seen = {}
for row in rows:
    if row['id'] in seen:
        problems.append(f"Doppelte Nummer {row['id']}")
    seen[row['id']] = row
known = set(seen)
for row in rows:
    for ref in re.findall(r'\bE-\d{3}\b', row['text']):
        if ref not in known:
            problems.append(f"{row['file']}: Verweis auf unbekannte Entscheidung {ref}")

if problems:
    for p in sorted(set(problems)):
        print(f"FEHLER: {p}")
    sys.exit(1)

out = ["# Index der Entscheidungen", "",
       "Erzeugt von `_tools/build-index.sh` — nicht von Hand bearbeiten. Regeln und Vorlage: [README](README.md).", "",
       "| Nr. | Titel | Datum | Status | Entschieden von | Offen |",
       "|---|---|---|---|---|---|"]
for row in rows:
    out.append(f"| [{row['id']}]({row['file']}) | {row['title']} | {row['date']} | {row['status']} | {row['by']} | {'ja' if row['open'] else '–'} |")
proposed = [r for r in rows if r['status'] == 'vorgeschlagen']
if proposed:
    out += ["", "## Bestätigung des Auftraggebers offen", ""]
    out += [f"- [{r['id']}]({r['file']}) — {r['title']}" for r in proposed]
(dir / 'index.md').write_text('\n'.join(out) + '\n', encoding='utf-8')
open_count = sum(1 for r in rows if r['open'])
print(f"OK: {len(rows)} Entscheidungen, davon {len(proposed)} vorgeschlagen, {open_count} mit offenen Einzelheiten; decisions/index.md geschrieben")
PYEOF