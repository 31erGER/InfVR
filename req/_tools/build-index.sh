#!/usr/bin/env bash
# Prüft die Requirement-Dateien und erzeugt req/index.md.
# Bash-Gegenstück zu build-index.ps1 (gleiche Prüfungen, gleiches Ausgabeformat),
# damit der Index auch ohne PowerShell erzeugt werden kann.
# Aufruf:  bash req/_tools/build-index.sh
# Exit-Code 1, wenn eine Prüfung fehlschlägt (doppelte IDs, fehlende Pflichtfelder, tote Verweise).
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
python3 - <<'PYEOF'
import re, sys
from collections import OrderedDict
from pathlib import Path

req_dir = Path('.')
files = sorted(p for p in req_dir.glob('*.md')
               if re.match(r'^\d\d-', p.name) and not p.name.startswith('00-'))
reqs, problems = [], []

for f in files:
    current = None
    for line in f.read_text(encoding='utf-8').splitlines():
        m = re.match(r'^### ([A-Z]+-\d{3}) — (.+)$', line)
        if m:
            current = {'id': m.group(1), 'title': m.group(2), 'file': f.name,
                       'priority': None, 'engine': None, 'status': None, 'phase': None,
                       'has_statement': False, 'ak_count': 0, 'has_source': False, 'refs': []}
            reqs.append(current)
            continue
        if re.match(r'^#{1,2} ', line):
            current = None
            continue
        if current is None:
            continue
        m = re.search(r'\*\*Priorität:\*\*\s+(\S+)', line)
        if m: current['priority'] = m.group(1)
        m = re.search(r'\*\*Engine-Bezug:\*\*\s+(.+?)\s+·', line)
        if m: current['engine'] = m.group(1)
        m = re.search(r'\*\*Status:\*\*\s+(\S+)', line)
        if m: current['status'] = m.group(1)
        m = re.search(r'\*\*Phase:\*\*\s+(\d+)', line)
        if m: current['phase'] = m.group(1)
        if re.match(r'^- \*\*Anforderung:\*\*\s+\S', line):
            current['has_statement'] = True
        if re.match(r'^\s+- AK\d+:', line):
            current['ak_count'] += 1
        if re.match(r'^- \*\*Quelle:\*\*\s+\S', line):
            current['has_source'] = True
        m = re.match(r'^- \*\*Abhängigkeiten:\*\*\s+(.+)$', line)
        if m:
            current['refs'] = re.findall(r'[A-Z]+-\d{3}', m.group(1))

by_id = {}
for r in reqs:
    if r['id'] in by_id:
        problems.append(f"Doppelte ID {r['id']} in {r['file']} und {by_id[r['id']]['file']}")
    else:
        by_id[r['id']] = r
prefixes = sorted({r['id'].split('-')[0] for r in reqs})

for r in reqs:
    if r['priority'] not in ('MUSS', 'SOLL', 'KANN'):
        problems.append(f"{r['id']}: Priorität fehlt oder ungültig ('{r['priority']}')")
    if not r['engine']:
        problems.append(f"{r['id']}: Engine-Bezug fehlt")
    if not r['status']:
        problems.append(f"{r['id']}: Status fehlt")
    if not r['has_statement']:
        problems.append(f"{r['id']}: Anforderungssatz fehlt")
    if r['ak_count'] < 1:
        problems.append(f"{r['id']}: kein Akzeptanzkriterium")
    if not r['has_source']:
        problems.append(f"{r['id']}: Quelle fehlt")
    for ref in r['refs']:
        if ref not in by_id:
            problems.append(f"{r['id']}: Abhängigkeit {ref} existiert nicht")

pattern = r'\b(?:' + '|'.join(prefixes) + r')-\d{3}\b'
for f in sorted(p for p in req_dir.glob('*.md') if p.name != 'index.md'):
    for ref in re.findall(pattern, f.read_text(encoding='utf-8')):
        if ref not in by_id:
            problems.append(f"{f.name}: Verweis auf unbekannte ID {ref}")

def counts(group):
    return (sum(1 for r in group if r['priority'] == 'MUSS'),
            sum(1 for r in group if r['priority'] == 'SOLL'),
            sum(1 for r in group if r['priority'] == 'KANN'))

out = ['# Index aller Requirements', '',
       'Erzeugt von `_tools/build-index.sh` — nicht von Hand bearbeiten.', '',
       '## Übersicht', '',
       '| Datei | Präfixe | MUSS | SOLL | KANN | Summe |',
       '|---|---|---:|---:|---:|---:|']
by_file = OrderedDict()
for r in reqs:
    by_file.setdefault(r['file'], []).append(r)
for name, group in by_file.items():
    m, s, k = counts(group)
    out.append(f"| [{name}]({name}) | {', '.join(dict.fromkeys(r['id'].split('-')[0] for r in group))} | {m} | {s} | {k} | {len(group)} |")
m, s, k = counts(reqs)
out.append(f"| **Gesamt** | | **{m}** | **{s}** | **{k}** | **{len(reqs)}** |")
out.append('')
engine_bound = sum(1 for r in reqs if r['engine'] != 'neutral')
out.append(f"Engine-gebunden (Engine-Bezug ungleich `neutral`): **{engine_bound}** von {len(reqs)}.")
out.append('')
phased = [r for r in reqs if r['phase'] and r['status'] not in ('verworfen', 'zurückgestellt')]
if phased:
    out += ['## Zielprodukt nach Phase', '',
            'Nur Requirements mit Phase (Datei 18), ohne verworfene und zurückgestellte.', '',
            '| Phase | MUSS | SOLL | KANN | Summe | IDs |',
            '|---|---:|---:|---:|---:|---|']
    by_phase = OrderedDict()
    for r in sorted(phased, key=lambda r: r['phase']):  # wie in build-index.ps1: lexikografisch (1, 10, 11, …)
        by_phase.setdefault(r['phase'], []).append(r)
    for phase, group in by_phase.items():
        pm, ps, pk = counts(group)
        out.append(f"| {phase} | {pm} | {ps} | {pk} | {len(group)} | {', '.join(r['id'] for r in group)} |")
    out.append('')
out += ['## Alle Requirements', '',
        '| ID | Titel | Priorität | Phase | Engine-Bezug | Status | AKs | Datei |',
        '|---|---|---|:-:|---|---|---:|---|']
for r in reqs:
    out.append(f"| {r['id']} | {r['title']} | {r['priority']} | {r['phase'] or '–'} | {r['engine']} | {r['status']} | {r['ak_count']} | [{r['file']}]({r['file']}) |")
(req_dir / 'index.md').write_text('\n'.join(out).rstrip() + '\n', encoding='utf-8')

print(f"{len(reqs)} Requirements in {len(files)} Dateien  (MUSS {m} / SOLL {s} / KANN {k}), {sum(r['ak_count'] for r in reqs)} Akzeptanzkriterien")
if problems:
    print(f"\n{len(problems)} Problem(e):")
    for p in problems:
        print(f"  - {p}")
    sys.exit(1)
print('Keine Probleme gefunden.')
PYEOF