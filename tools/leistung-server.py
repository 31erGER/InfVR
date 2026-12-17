#!/usr/bin/env python3
"""Leistungsziele im Server-Modus (DIST-020/AK3, DIST-006).

Aufgerufen von tools/leistung-server.sh in container/bildschirm.Dockerfile ohne Netz. Misst
am gebauten Archiv des Server-Modus dieselben Größen wie die Ende-zu-Ende-Prüfung der
Desktop-App (crates/app-tauri/tests/e2e.rs), mit WebKitGTK als Browser:

  DIST-006/AK3  Kaltstart des Programms (Dienst läuft noch nicht) bis zur bedienbaren
                Oberfläche: verbunden mit dem Dienst. Der Browser läuft schon, wie beim
                Anwender; gemessen wird ab dem Start von infvr-server.
  Speicher      PSS von Server samt Dienst und von der Oberfläche im Browser (Web-Prozesse).
  RES-001/AK2   Wachstum durch Ausgabe der simulierten Engine bei Standardeinstellung.

Mit INFVR_WIE_HUELLE=1 stellt das Skript WebKitGTK ein wie die Hülle der Desktop-App
(crates/app-tauri/src/shell.rs: ohne Hardwarebeschleunigung, Cache für Dokumente, ohne
Seiten-Cache; WEBKIT_DISABLE_DMABUF_RENDERER=1 setzt der Aufrufer), sonst bleiben die
Vorgaben von WebKitGTK wie in einem gewöhnlichen Browser.

Speicherstände sind jeweils das Kleinste aus drei Proben im Abstand von einer Sekunde, damit
eine vorübergehende Belegung (Speicherbereinigung des Web-Prozesses) nicht als Stand zählt.

Aufruf:  python3 tools/leistung-server.py <archiv> <mock-engine> <bericht>
Erfolg: Zeilen „MESSUNG …“ im Bericht und auf der Standardausgabe. Fehler: Exit-Code 1.
"""
import json
import os
import socket
import subprocess
import sys
import tarfile
import tempfile
import time
import traceback
import urllib.request
import uuid

import gi

gi.require_version('Gtk', '3.0')
gi.require_version('WebKit2', '4.1')
from gi.repository import GLib, Gtk, WebKit2  # noqa: E402

ARCHIV, MOCK, BERICHT = sys.argv[1:4]
WIE_HUELLE = os.environ.get('INFVR_WIE_HUELLE') == '1'
# Zahl der Fluten zu je 200 000 Zeilen (Vorgabe wie e2e.rs: eine, danach drei weitere)
FLUTEN = int(os.environ.get('INFVR_FLUTEN', '4'))
PORT = 8787
BASIS = f'http://127.0.0.1:{PORT}'
# Grenzwerte wie in crates/app-tauri/tests/e2e.rs
START_GRENZE_S = 3.0
WACHSTUM_GRENZE_MB = 80
SCHWANKUNG_MB = 30

zeilen: list[str] = []


def messung(text):
    zeilen.append(f'MESSUNG {text}')
    print(f'MESSUNG {text}', flush=True)


def offen(port):
    with socket.socket() as s:
        s.settimeout(0.05)
        return s.connect_ex(('127.0.0.1', port)) == 0


def rpc(method, params=None):
    req = urllib.request.Request(
        BASIS + '/api/rpc',
        data=json.dumps({'method': method, 'params': params}).encode(),
        headers={'content-type': 'application/json', 'origin': BASIS},
    )
    with urllib.request.urlopen(req, timeout=120) as r:
        body = json.load(r)
    if body.get('Err') is not None:
        raise RuntimeError(f'{method}: {body["Err"]}')
    return body.get('Ok')


def baum(wurzel):
    """Prozess und alle Nachfahren."""
    kinder = {}
    for pid in os.listdir('/proc'):
        if not pid.isdigit():
            continue
        try:
            with open(f'/proc/{pid}/stat') as f:
                teile = f.read().rsplit(')', 1)[1].split()
            kinder.setdefault(int(teile[1]), []).append(int(pid))
        except OSError:
            continue
    alle, offen_ = [], [wurzel]
    while offen_:
        p = offen_.pop()
        alle.append(p)
        offen_.extend(kinder.get(p, []))
    return alle


def name(pid):
    try:
        with open(f'/proc/{pid}/comm') as f:
            return f.read().strip()
    except OSError:
        return ''


def pss_mb(pids):
    summe = 0
    for pid in pids:
        try:
            with open(f'/proc/{pid}/smaps_rollup') as f:
                for zeile in f:
                    if zeile.startswith('Pss:'):
                        summe += int(zeile.split()[1])
        except OSError:
            continue
    return summe // 1024


def web_prozesse():
    eigene = os.getpid()
    return [p for p in baum(eigene) if name(p).startswith('WebKit')]


class Lauf:
    def __init__(self, ablauf):
        self.fenster = Gtk.Window()
        self.ansicht = WebKit2.WebView()
        if WIE_HUELLE:
            self.ansicht.get_context().set_cache_model(WebKit2.CacheModel.DOCUMENT_VIEWER)
            einstellungen = self.ansicht.get_settings()
            einstellungen.set_hardware_acceleration_policy(WebKit2.HardwareAccelerationPolicy.NEVER)
            einstellungen.set_enable_page_cache(False)
        self.fenster.add(self.ansicht)
        self.fenster.resize(1440, 900)
        self.fenster.show_all()
        self.ablauf = ablauf
        self.fehler = None

    def los(self):
        GLib.idle_add(lambda: (self.weiter(None), False)[1])
        Gtk.main()

    def weiter(self, wert, fehler=None):
        try:
            befehl = self.ablauf.throw(fehler) if fehler else self.ablauf.send(wert)
        except StopIteration:
            Gtk.main_quit()
            return
        except BaseException as e:  # noqa: BLE001
            self.fehler = e
            traceback.print_exc()
            Gtk.main_quit()
            return
        art = befehl[0]
        if art == 'js':
            self.ansicht.evaluate_javascript(befehl[1], -1, None, None, None, self.js_fertig, None)
        elif art == 'warte':
            GLib.timeout_add(befehl[1], lambda: (self.weiter(None), False)[1])
        elif art == 'lade':
            self.ansicht.load_uri(befehl[1])
            GLib.idle_add(lambda: (self.weiter(None), False)[1])

    def js_fertig(self, ansicht, ergebnis, _daten):
        try:
            wert = ansicht.evaluate_javascript_finish(ergebnis)
            text = None if wert.is_undefined() or wert.is_null() else wert.to_string()
        except GLib.Error:
            text = None
        self.weiter(text)


def ablauf(arbeit, umgebung):
    # Browser warm: eine leere Seite, damit der Web-Prozess schon läuft
    yield ('lade', 'about:blank')
    yield ('warte', 1500)

    beginn = time.monotonic()
    server = subprocess.Popen([os.path.join(arbeit, 'infvr-server', 'infvr-server')], env=umgebung,
                              stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                              stderr=open(os.path.join(arbeit, 'server.log'), 'w'))
    try:
        while not offen(PORT):
            if time.monotonic() - beginn > 30:
                raise RuntimeError('infvr-server lauscht nicht')
            yield ('warte', 10)
        yield ('lade', BASIS + '/')
        while True:
            # Rahmen steht und der Hinweis „verbindet …“ ist weg
            wert = yield ('js', "!!document.querySelector('nav.rail') && !document.querySelector('p.banner[role=status]')")
            if wert == 'true':
                break
            if time.monotonic() - beginn > 30:
                raise RuntimeError('Oberfläche verbindet sich nicht')
            yield ('warte', 10)
        dauer = time.monotonic() - beginn
        messung(f'DIST-006/AK3 Start bis zur bedienbaren Oberfläche: {dauer:.2f} s (Grenze {START_GRENZE_S:.0f} s, '
                'Kaltstart mit Dienst, Browser läuft schon)')
        if dauer >= START_GRENZE_S:
            raise RuntimeError(f'DIST-006/AK3: {dauer:.2f} s')

        yield ('warte', 3000)
        dienst = [server.pid]
        ui = web_prozesse()
        teile = ', '.join(f'{name(p)} {pss_mb([p])} MB' for p in dienst + ui)
        messung(f'Speicher: Oberfläche im Browser {pss_mb(ui)} MB + Server mit Dienst {pss_mb(dienst)} MB PSS – {teile}')

        # RES-001/AK2, AK3: Ausgabe der simulierten Engine wie in e2e.rs
        engine = rpc('engines.register', {'program': MOCK, 'name': 'simuliert'})['installation']['id']

        def starte(extra):
            try:
                rpc('stop')
            except RuntimeError:
                pass
            # Höchstens ein Server: warten, bis der vorige beendet ist
            ende = time.monotonic() + 60
            while rpc('status')['state']['state'] not in ('idle', 'crashed', 'exited'):
                if time.monotonic() > ende:
                    raise RuntimeError('voriger Server endet nicht')
                yield ('warte', 50)
            with socket.socket() as s:
                s.bind(('127.0.0.1', 0))
                frei = s.getsockname()[1]
            preset = {
                'id': str(uuid.uuid4()), 'name': 'Messung', 'engine_id': engine,
                'settings': {'model_ref': 'org/model', 'values': {'--port': frei}, 'env': {}, 'secret_env': {},
                             'raw_extra': extra},
                'schema_version_snapshot': '1.0.0', 'updated_at': '', 'default_for_model': False,
                'aliases': [], 'single_model': False,
            }
            rpc('server.start', {'preset': preset})
            ende = time.monotonic() + 60
            while rpc('status')['state']['state'] != 'ready':
                if time.monotonic() > ende:
                    raise RuntimeError('simulierte Engine wird nicht bereit')
                yield ('warte', 50)

        proben = []

        def messe():
            # Server samt Dienst im selben Prozess und die Oberfläche, ohne die Engine (wie e2e.rs);
            # das Kleinste aus drei Proben im Abstand von einer Sekunde
            proben.clear()
            for _ in range(3):
                proben.append(pss_mb([server.pid] + web_prozesse()))
                yield ('warte', 1000)

        yield from starte([])
        yield ('warte', 3000)
        yield from messe()
        grund = min(proben)
        stände = []
        for _ in range(FLUTEN):
            yield from starte(['--simulate-log-flood', '200000'])
            ende = time.monotonic() + 120
            while not any('FLOOD_DONE' in z for z in rpc('status').get('lines', [])):
                if time.monotonic() > ende:
                    raise RuntimeError('Flut endet nicht')
                yield ('warte', 100)
            # Die Oberfläche zeichnet nach; danach ist der Stand eingeschwungen.
            yield ('warte', 5000)
            yield from messe()
            stände.append(min(proben))
            teile = ', '.join(f'{name(p)} {pss_mb([p])}' for p in [server.pid] + web_prozesse())
            print(f'VERLAUF nach Flut {len(stände)}: {stände[-1]} MB PSS (Grundbedarf {grund} MB; {teile})', flush=True)
        rpc('stop')
        erste, spitze = stände[0], max(stände[1:])
        messung(f'RES-001/AK2 Wachstum durch Ausgabe: +{max(erste - grund, 0)} MB nach 200 000 Zeilen, danach Spitze '
                f'+{max(spitze - erste, 0)} MB über drei weitere Fluten (Grenze {WACHSTUM_GRENZE_MB} MB, Schwankung '
                f'{SCHWANKUNG_MB} MB; Grundbedarf {grund} MB PSS)')
        if erste - grund > WACHSTUM_GRENZE_MB or spitze - erste > SCHWANKUNG_MB:
            raise RuntimeError(f'RES-001/AK2: Grundbedarf {grund}, danach {stände} MB')
    finally:
        server.terminate()
        try:
            server.wait(10)
        except subprocess.TimeoutExpired:
            server.kill()


def main():
    arbeit = tempfile.mkdtemp(prefix='infvr-leistung-')
    with tarfile.open(ARCHIV) as t:
        t.extractall(arbeit, filter='data')
    heim = os.path.join(arbeit, 'heim')
    lauf = os.path.join(arbeit, 'lauf')
    os.makedirs(heim)
    os.makedirs(lauf, mode=0o700)
    umgebung = dict(os.environ, HOME=heim, XDG_RUNTIME_DIR=lauf, XDG_DATA_HOME=os.path.join(heim, 'daten'),
                    XDG_CONFIG_HOME=os.path.join(heim, 'konfig'), XDG_CACHE_HOME=os.path.join(heim, 'cache'),
                    XDG_STATE_HOME=os.path.join(heim, 'zustand'))
    l = Lauf(ablauf(arbeit, umgebung))
    l.los()
    with open(BERICHT, 'w') as f:
        f.write('\n'.join(zeilen) + '\n')
    if l.fehler:
        print(f'FEHLER: {l.fehler}')
        log = os.path.join(arbeit, 'server.log')
        if os.path.exists(log):
            print(open(log).read()[-3000:])
        sys.exit(1)


if __name__ == '__main__':
    main()
