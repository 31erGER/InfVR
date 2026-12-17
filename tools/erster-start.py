#!/usr/bin/env python3
"""Vom leeren Archiv zum Modellwechsel, bedient nur über die Oberfläche (START-003/AK4).

Aufgerufen von tools/erster-start.sh in container/bildschirm.Dockerfile ohne Netz. Entpackt das
Archiv des Server-Modus, startet infvr-server und folgt in WebKitGTK dem Einrichtungsassistenten:
Engine eintragen, Modell wählen, Template speichern, Adresse einschalten, Testanfrage. Dann auf
demselben Weg ein zweites Modell mit einer zweiten Engine. Danach fragt ein Client wie Paperclip
abwechselnd beide Modellnamen an; nach jeder Antwort muss genau ein Engine-Prozess laufen, und
zwar der zum angefragten Modell.

Aufruf:  python3 tools/erster-start.py <archiv> <mock-engine> [<ordner für Bilder>]
Erfolg: eine Zeile. Fehler: Schritt, sichtbarer Text und Protokoll des Servers, Exit-Code 1.
"""
import json
import os
import shutil
import socket
import subprocess
import sys
import tarfile
import tempfile
import time
import urllib.request

from webansicht import Steuerung, bis, js

ARCHIV, MOCK = sys.argv[1:3]
BILDER = sys.argv[3] if len(sys.argv) > 3 else None
BASIS = 'http://127.0.0.1:8787'
ENDPUNKT = 'http://127.0.0.1:8788/v1'
WECHSEL = 6

schritt = 'Start'
bild = 0

HILFEN = r"""
window.__knopf = (text, wurzel) => [...(wurzel || document).querySelectorAll('button')]
  .find((b) => b.textContent.trim() === text || b.getAttribute('aria-label') === text);
window.__klick = (text, wurzel) => {
  const b = __knopf(text, wurzel);
  if (!b) throw new Error('Schaltfläche fehlt: ' + text);
  if (b.disabled) throw new Error('Schaltfläche gesperrt: ' + text);
  b.click();
  return true;
};
window.__schreib = (wahl, text) => {
  const i = document.querySelector(wahl);
  if (!i) throw new Error('Feld fehlt: ' + wahl);
  i.value = text;
  i.dispatchEvent(new Event('input', { bubbles: true }));
  return true;
};
true;
"""


def klick(text, wurzel=None):
    """Wartet auf eine bedienbare Schaltfläche und drückt sie."""
    wo = f', document.querySelector({json.dumps(wurzel)})' if wurzel else ''
    yield from bis(f'__knopf({json.dumps(text)}{wo}) && !__knopf({json.dumps(text)}{wo}).disabled')
    yield js(f'return __klick({json.dumps(text)}{wo});')
    yield ('warte', 150)


def foto(name):
    global bild
    if not BILDER:
        return
    yield ('warte', 400)
    bild += 1
    yield ('foto', os.path.join(BILDER, f'{bild:02d}-{name}.png'))


def engines():
    """Laufende Prozesse der simulierten Engine: (Programm, Modell)."""
    gefunden = []
    for pid in os.listdir('/proc'):
        if not pid.isdigit():
            continue
        try:
            with open(f'/proc/{pid}/cmdline', 'rb') as f:
                teile = f.read().decode(errors='replace').split('\0')
        except OSError:
            continue
        if len(teile) > 2 and teile[0].endswith('mock-engine') and teile[1] == 'serve':
            gefunden.append((teile[0], teile[2]))
    return gefunden


def anfrage(modell):
    """Was ein OpenAI-kompatibler Client sendet; Modell aus der Antwort."""
    req = urllib.request.Request(
        ENDPUNKT + '/chat/completions',
        data=json.dumps({'model': modell, 'stream': False, 'messages': [{'role': 'user', 'content': 'Hallo'}]}).encode(),
        headers={'content-type': 'application/json', 'authorization': 'Bearer beliebig'},
    )
    with urllib.request.urlopen(req, timeout=60) as r:
        text = r.read().decode()
    # die simulierte Engine antwortet immer als Strom
    for zeile in text.splitlines():
        if zeile.startswith('data: {'):
            return json.loads(zeile[6:])['model']
    return json.loads(text)['model']


def richte_ein(programm, ordner, modell, erstes):
    """Ein Gang durch den Assistenten. Keine andere Ansicht, keine Schnittstelle (AK2)."""
    global schritt
    schritt = f'{modell}: Engine'
    if not erstes:
        # gewählt ist die vorhandene Engine; hier soll es eine zweite sein
        yield from klick('Engine ändern')
    yield from bis("document.querySelector('#setup-program')")
    yield from foto('engine')
    yield js(f"return __schreib('#setup-program', {json.dumps(programm)});")
    yield from klick('Eintragen', '[data-testid=setup]')

    schritt = f'{modell}: Modell'
    yield from bis("document.querySelector('[data-testid=setup-engine].done')")
    if erstes:
        # ein Ordner für alle Engines, sofort geprüft (MDL-018)
        yield from bis("document.querySelector('#folder-models-path')")
        yield js(f"return __schreib('#folder-models-path', {json.dumps(ordner)});")
        yield from klick('Modellordner übernehmen')
        yield from bis("document.querySelector('[data-testid=folder-result]')?.textContent.includes('2 Modelle gefunden')")
        yield from foto('ordner')
    yield from bis(f"__knopf({json.dumps(modell + ' verwenden')})")
    yield from foto('modell')
    yield from klick(modell + ' verwenden')

    schritt = f'{modell}: Template'
    yield from bis("document.querySelector('#setup-alias')?.value")
    yield from foto('template')
    name = json.loads((yield js("return document.querySelector('#setup-alias').value;")))
    if erstes:
        # Der Vorschlag liegt neben dem Modellordner (START-003/AK9) …
        neben = os.path.join(os.path.dirname(ordner), 'templates')
        vorschlag = json.loads((yield js("return document.querySelector('#setup-dir').value;")))
        if vorschlag != neben:
            raise RuntimeError(f'Ordner für Templates: „{vorschlag}“ statt „{neben}“')
        # … und ein Blick zurück verwirft nichts (AK10).
        name += '-eigen'
        yield js(f"return __schreib('#setup-alias', {json.dumps(name)});")
        yield from klick('Modell ändern')
        yield from klick('Beibehalten')
        yield from bis(f"document.querySelector('#setup-alias')?.value === {json.dumps(name)}")
    yield from klick('Template speichern')
    if erstes:
        yield from bis("document.querySelector('[data-testid=setup-template].done')")
        if len(os.listdir(neben)) != 1:
            raise RuntimeError(f'in {neben} liegt nicht genau ein Template')

    schritt = f'{modell}: Verbinden'
    if erstes:
        yield from klick('Adresse einschalten')
    yield from klick('Testanfrage senden')
    yield from bis("document.querySelector('[data-testid=setup-answer]') || document.querySelector('[data-testid=setup-error]')", 60000)
    antwort = json.loads((yield js("return document.querySelector('[data-testid=setup-connect]').innerText;")))
    if 'Hallo aus der Mock-Engine' not in antwort or ENDPUNKT not in antwort:
        raise RuntimeError(f'keine Antwort über den Modell-Endpunkt: {antwort}')
    yield from foto('antwort')
    return name


def ablauf(zweite, ordner, ergebnis):
    global schritt
    yield ('lade', BASIS + '/')
    yield ('js', HILFEN)
    schritt = 'Assistent öffnet sich von selbst'
    yield from bis("document.querySelector('[data-testid=setup]')")

    a = yield from richte_ein(MOCK, ordner, 'Qwen4-Mini', True)
    yield from klick('Weiteres Modell einrichten')
    b = yield from richte_ein(zweite, ordner, 'Qwen38-Mini', False)
    yield from klick('Fertig')

    schritt = 'Startseite'
    yield from bis("document.querySelector('[data-testid=templates]')")
    tafel = json.loads((yield js("return document.querySelector('[data-testid=templates]').innerText;")))
    for name in (a, b):
        if name not in tafel:
            raise RuntimeError(f'„{name}“ fehlt auf der Startseite: {tafel}')
    if 'mock-engine 2' not in tafel:
        raise RuntimeError(f'die beiden Engines sind nicht zu unterscheiden: {tafel}')
    yield from foto('startseite')

    schritt = 'Wechsel per Anfrage'
    soll = {a: (MOCK, 'Qwen4-Mini'), b: (zweite, 'Qwen38-Mini')}
    beginn = time.monotonic()
    for i in range(WECHSEL):
        name = a if i % 2 == 0 else b
        geantwortet = anfrage(name)
        if geantwortet != name:
            raise RuntimeError(f'Antwort von „{geantwortet}“ statt „{name}“')
        laufend = engines()
        if len(laufend) != 1 or laufend[0][0] != soll[name][0] or not laufend[0][1].endswith(soll[name][1]):
            raise RuntimeError(f'nach der Anfrage an „{name}“ laufen: {laufend}')
    ergebnis['dauer'] = (time.monotonic() - beginn) / WECHSEL
    ergebnis['namen'] = (a, b)
    # Die Oberfläche zeigt den Wechsel ohne Zutun.
    yield from bis(f"[...document.querySelectorAll('[data-testid=templates] tr')].some((z) => z.innerText.includes({json.dumps(b)}) && z.innerText.includes('läuft'))")
    yield from foto('nach-dem-wechsel')


def main():
    arbeit = tempfile.mkdtemp(prefix='infvr-erster-start-')
    with tarfile.open(ARCHIV) as t:
        t.extractall(arbeit, filter='data')
    heim = os.path.join(arbeit, 'heim')
    lauf = os.path.join(arbeit, 'lauf')
    ordner = os.path.join(heim, 'modelle')
    os.makedirs(lauf, mode=0o700)
    for modell in ('Qwen4-Mini', 'Qwen38-Mini'):
        ziel = os.path.join(ordner, modell)
        os.makedirs(ziel)
        with open(os.path.join(ziel, 'config.json'), 'w', encoding='utf-8') as f:
            json.dump({'architectures': ['Qwen3ForCausalLM'], 'model_type': 'qwen3', 'max_position_embeddings': 40960}, f)
        with open(os.path.join(ziel, 'model.safetensors'), 'wb') as f:
            f.truncate(700_000_000)
    zweite = os.path.join(heim, 'zweite-engine', 'mock-engine')
    os.makedirs(os.path.dirname(zweite))
    shutil.copy(MOCK, zweite)

    umgebung = {'HOME': heim, 'XDG_RUNTIME_DIR': lauf, 'PATH': '/usr/bin:/bin', 'LANG': 'C.UTF-8'}
    protokoll = os.path.join(arbeit, 'server.log')
    with open(protokoll, 'w', encoding='utf-8') as ziel:
        server = subprocess.Popen([os.path.join(arbeit, 'infvr-server', 'infvr-server')], env=umgebung,
                                  stdin=subprocess.DEVNULL, stdout=ziel, stderr=subprocess.STDOUT)
    st = None
    ergebnis = {}
    try:
        ende = time.monotonic() + 20
        while True:
            with socket.socket() as s:
                if s.connect_ex(('127.0.0.1', 8787)) == 0:
                    break
            if time.monotonic() > ende or server.poll() is not None:
                raise RuntimeError('infvr-server startet nicht')
            time.sleep(0.1)
        st = Steuerung()

        def mit_text():
            """Bei einem Fehler gehört der sichtbare Text zur Meldung."""
            try:
                yield from ablauf(zweite, ordner, ergebnis)
            except Exception as e:  # noqa: BLE001
                text = yield js("return document.body.innerText;")
                raise RuntimeError(f'{e}\n--- sichtbar\n{json.loads(text)[:3000]}') from None

        st.starte(mit_text())
        if st.fehler:
            raise st.fehler
    except Exception as e:  # noqa: BLE001
        print(f'FEHLER: START-003/AK4, Schritt „{schritt}“: {e}')
        with open(protokoll, encoding='utf-8') as f:
            print('--- infvr-server\n' + ''.join(f.readlines()[-25:]))
        return 1
    finally:
        server.terminate()
        try:
            server.wait(15)
        except subprocess.TimeoutExpired:
            server.kill()
    a, b = ergebnis['namen']
    print(f'OK: START-003/AK4: leeres Archiv → Assistent → „{a}“ und „{b}“ mit zwei Engines; {WECHSEL} Anfragen im Wechsel, '
          f'je {ergebnis["dauer"]:.1f} s, immer genau ein Engine-Prozess')
    return 0


if __name__ == '__main__':
    sys.exit(main())
