#!/usr/bin/env python3
"""Bildschirmfotos der Oberfläche in WebKitGTK (UI-003 AK5, Spec v1.7 §8).

Aufgerufen von tools/bildschirmfotos.sh in container/bildschirm.Dockerfile, im Netz des
Containers der Oberfläche (Vite unter http://127.0.0.1:5173). Legt Beispieldaten über die
Schnittstelle an, fotografiert jede Ansicht und die im Browser erreichbaren Dialoge in
beiden Farbschemata und drei Breiten und schreibt die Befunde nach <ziel>/bericht.txt.

Aufruf:  python3 tools/bildschirmfotos.py <zielordner>
"""
import json
import os
import sys
import time
import traceback
import urllib.request
import uuid

import gi

gi.require_version('Gtk', '3.0')
gi.require_version('WebKit2', '4.1')
from gi.repository import GLib, Gtk, WebKit2  # noqa: E402

BASIS = 'http://127.0.0.1:5173'
ARGUMENTE = [a for a in sys.argv[1:] if not a.startswith('--')]
ZIEL = ARGUMENTE[0] if ARGUMENTE else 'dist/bildschirmfotos'
# --nur-belege: nur Farbschema, Unschärfe, Schriften und Leistung, keine Fotos
NUR_BELEGE = '--nur-belege' in sys.argv
BREITEN = [(1440, 1000, 'breit'), (1024, 800, 'mittel'), (390, 844, 'schmal')]
ANSICHTEN = [('Dashboard', 'dashboard'), ('Parameter', 'parameter'), ('Modelle', 'modelle'),
             ('Empfehlungen', 'empfehlungen'), ('Engines', 'engines'), ('Einstellungen', 'einstellungen')]

bericht: list[str] = []
befunde: list[str] = []
fotos = 0


# ---------------------------------------------------------------- Schnittstelle des Dienstes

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


def beispieldaten():
    """Simulierte Engine, ein Modellordner, zwei Presets, laufender Server mit Ausgabe."""
    engine = rpc('engines.register', {'program': '/work/target/debug/mock-engine', 'name': 'vLLM (simuliert)'})
    engine_id = engine['installation']['id']
    rpc('catalog.sources.add', {'path': '/home/infvr/.local/modelle'})
    rpc('catalog.scan')
    frist = time.time() + 60
    while rpc('catalog.list')['scan']['running']:
        if time.time() > frist:
            raise RuntimeError('Einlesen des Katalogs endet nicht')
        time.sleep(0.3)
    modell = '/home/infvr/.local/modelle/Qwen3-8B'

    def preset(name, port, extra, standard):
        return {
            'id': str(uuid.uuid4()), 'name': name, 'engine_id': engine_id,
            # Durchsatz für die Anzeige im Dashboard (UI-008/AK4)
            'settings': {'model_ref': modell, 'values': {'--port': port}, 'env': {'MOCK_TOKENS_PER_S': '180'},
                         'raw_extra': extra, 'secret_env': {}},
            'schema_version_snapshot': '1.0.0', 'updated_at': '', 'default_for_model': standard,
            'aliases': [], 'single_model': False,
        }

    lang = preset('Qwen3 8B · langer Kontext', 8001,
                  ['--simulate-log-flood', '40', '--simulate-ticker-ms', '100'], True)
    schnell = preset('Qwen3 8B · schnell', 8002, [], False)
    gespeichert = []
    for p in (lang, schnell):
        r = rpc('presets.save', {'preset': p})
        # gestartet wird das gespeicherte Preset, samt Zuordnung zum Katalog
        if isinstance(r, dict) and 'preset' in r:
            r = r['preset']
        gespeichert.append(r if isinstance(r, dict) and 'settings' in r else p)
    rpc('server.start', {'preset': gespeichert[0]})
    # Ziel des festen Modellnamens (UI-006): das laufende Preset
    rpc('gateway.set_target', {'preset_id': gespeichert[0]['id'], 'start': False})


# ---------------------------------------------------------------- Ablaufsteuerung

HILFEN = r"""
window.__k = (text, wurzel) => {
  const b = [...(wurzel || document).querySelectorAll('button')]
    .find((b) => b.textContent.trim() === text || b.getAttribute('aria-label') === text);
  if (!b) throw new Error('Schaltfläche fehlt: ' + text);
  b.click();
  return true;
};
window.__ueberstand = () => {
  const rollt = (el) => {
    for (let p = el.parentElement; p; p = p.parentElement) {
      const o = getComputedStyle(p).overflowX;
      if (o === 'auto' || o === 'scroll') return true;
    }
    return false;
  };
  const name = (el) => '<' + el.tagName.toLowerCase() + (el.className && typeof el.className === 'string'
    ? '.' + el.className.trim().split(/\s+/).join('.') : '') + '> ' + (el.textContent || '').trim().slice(0, 30);
  const raus = [...document.body.querySelectorAll('*')].filter((el) => {
    const r = el.getBoundingClientRect();
    return r.width > 0 && r.height > 0 && r.right > innerWidth + 1 && !rollt(el);
  }).slice(0, 4).map((el) => 'ragt über den rechten Rand: ' + name(el) + ' bis ' + Math.round(el.getBoundingClientRect().right) + ' px');
  // Waagerecht rollen dürfen nur Ausgaben und Textfelder (Terminal, Befehl, Antworten).
  // Ebenso Tabellen mit vielen Spalten (Modellkatalog) in schmaler Breite.
  const ausgabe = (el) => el.matches('pre, textarea, .well, .output, table, [role=table], .list') || el.closest('pre, .well, .output');
  const quer = [...document.body.querySelectorAll('*')].filter((el) => {
    const o = getComputedStyle(el).overflowX;
    return (o === 'auto' || o === 'scroll') && el.clientWidth > 0 && el.scrollWidth > el.clientWidth + 1 && !ausgabe(el);
  }).slice(0, 4).map((el) => {
    // Verursacher: das Element, das am weitesten nach rechts reicht
    const rechts = el.getBoundingClientRect().left + el.clientWidth;
    let weit = null;
    for (const k of el.querySelectorAll('*')) {
      const r = k.getBoundingClientRect();
      if (r.width > 0 && r.right > rechts + 1 && (!weit || r.width < weit.getBoundingClientRect().width)) weit = k;
    }
    return 'rollt waagerecht: ' + name(el) + ' (' + el.scrollWidth + ' statt ' + el.clientWidth + ' px'
      + (weit ? ', wegen ' + name(weit) + ' ' + Math.round(weit.getBoundingClientRect().width) + ' px breit' : '') + ')';
  });
  return raus.concat(quer);
};
true;
"""


class Steuerung:
    def __init__(self):
        self.fenster = Gtk.Window()
        self.fenster.set_decorated(False)
        self.ansicht = WebKit2.WebView()
        self.fenster.add(self.ansicht)
        self.fenster.resize(1440, 1000)
        self.fenster.show_all()
        self.ablauf = None
        self.fehler = None
        self.ansicht.connect('load-changed', self._geladen)
        self._beim_laden = None

    def starte(self, ablauf):
        self.ablauf = ablauf
        GLib.idle_add(lambda: (self._weiter(None), False)[1])
        Gtk.main()

    def _weiter(self, wert, fehler=None):
        try:
            befehl = self.ablauf.throw(fehler) if fehler else self.ablauf.send(wert)
        except StopIteration:
            Gtk.main_quit()
            return
        except BaseException as e:  # noqa: BLE001 – jeder Fehler beendet den Lauf mit Meldung
            self.fehler = e
            traceback.print_exc()
            Gtk.main_quit()
            return
        art = befehl[0]
        if art == 'js':
            self.ansicht.evaluate_javascript(befehl[1], -1, None, None, None, self._js_fertig, None)
        elif art == 'warte':
            GLib.timeout_add(befehl[1], lambda: (self._weiter(None), False)[1])
        elif art == 'lade':
            self._beim_laden = lambda: self._weiter(None)
            self.ansicht.load_uri(befehl[1])
        elif art == 'foto':
            self.ansicht.get_snapshot(WebKit2.SnapshotRegion.VISIBLE, WebKit2.SnapshotOptions.NONE,
                                      None, self._foto_fertig, befehl[1])
        else:
            self._weiter(None, RuntimeError(f'unbekannter Befehl {art}'))

    def _geladen(self, _ansicht, ereignis):
        if ereignis == WebKit2.LoadEvent.FINISHED and self._beim_laden:
            f, self._beim_laden = self._beim_laden, None
            GLib.idle_add(lambda: (f(), False)[1])

    def _js_fertig(self, ansicht, ergebnis, _daten):
        try:
            wert = ansicht.evaluate_javascript_finish(ergebnis)
            text = None if wert.is_undefined() or wert.is_null() else wert.to_string()
        except GLib.Error as e:
            self._weiter(None, RuntimeError(f'JavaScript: {e.message}'))
            return
        self._weiter(text)

    def _foto_fertig(self, ansicht, ergebnis, pfad):
        try:
            ansicht.get_snapshot_finish(ergebnis).write_to_png(pfad)
        except GLib.Error as e:
            self._weiter(None, RuntimeError(f'Foto {pfad}: {e.message}'))
            return
        self._weiter(pfad)


def js(code):
    """Ausdruck auswerten; Ergebnis als JSON-Text."""
    return ('js', f'JSON.stringify((() => {{ {code} }})())')


def bis(ausdruck, frist_ms=20000, schritt_ms=200):
    """Wartet, bis der Ausdruck wahr ist."""
    ende = time.time() + frist_ms / 1000
    while True:
        wert = yield js(f'return !!({ausdruck});')
        if wert == 'true':
            return
        if time.time() > ende:
            raise RuntimeError(f'Frist abgelaufen: {ausdruck}')
        yield ('warte', schritt_ms)


def foto(name):
    global fotos
    pfad = os.path.join(ZIEL, name + '.png')
    yield ('foto', pfad)
    fotos += 1


def pruefe_rand(name):
    wert = yield js('return __ueberstand();')
    funde = json.loads(wert)
    for f in funde:
        befunde.append(f'{name}: {f}')


def reiter(beschriftung):
    yield js(f"return __k({json.dumps(beschriftung)}, document.querySelector('nav.tabs'));")
    yield ('warte', 700)


def smoke_test():
    """Smoke-Test an den laufenden Server; das Ergebnis lebt nur in der Kachel."""
    yield from bis("[...document.querySelectorAll('button')].some((b) => b.textContent.trim() === 'Senden' && !b.disabled)", 60000)
    yield js("return __k('Senden');")
    yield from bis("[...document.querySelectorAll('button')].some((b) => b.textContent.trim() === 'Senden' && !b.disabled)", 30000)
    yield ('warte', 300)


def schliesse_dialog():
    yield js("""
      const d = document.querySelector('[role=dialog], [role=alertdialog]');
      if (!d) return false;
      const b = [...d.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Abbrechen');
      if (!b) throw new Error('Dialog ohne „Abbrechen“');
      b.click(); return true;""")
    yield ('warte', 300)


def messe_bilder(dauer_ms=4000):
    """Abstände der Bilder über requestAnimationFrame, während das Terminal läuft."""
    yield js(f"""
      window.__m = null; const t = []; let vor = performance.now(); const ende = vor + {dauer_ms};
      const f = (jetzt) => {{ t.push(jetzt - vor); vor = jetzt;
        if (jetzt < ende) requestAnimationFrame(f);
        else {{ t.sort((a, b) => a - b); window.__m = {{ bilder: t.length,
          mittel: t.reduce((a, b) => a + b, 0) / t.length, p95: t[Math.floor(t.length * 0.95)],
          max: t[t.length - 1], ueber50: t.filter((x) => x > 50).length }}; }} }};
      requestAnimationFrame(f); return true;""")
    yield from bis('window.__m', dauer_ms + 5000)
    wert = yield js('return window.__m;')
    return json.loads(wert)


# ---------------------------------------------------------------- Ablauf

def ablauf(st: Steuerung):
    gtk = Gtk.Settings.get_default()
    bericht.append(f'WebKitGTK {WebKit2.get_major_version()}.{WebKit2.get_minor_version()}.'
                   f'{WebKit2.get_micro_version()}, GTK {Gtk.get_major_version()}.{Gtk.get_minor_version()}')

    # 1. Farbschema der Web-Ansicht (Spec §5.3): Meldung und Änderung zur Laufzeit
    gtk.set_property('gtk-application-prefer-dark-theme', False)
    yield ('lade', BASIS)
    yield from bis("document.querySelector('nav.tabs')")
    yield ('js', HILFEN)
    zustand = """
      return { dunkel: matchMedia('(prefers-color-scheme: dark)').matches,
               hell: matchMedia('(prefers-color-scheme: light)').matches,
               ereignisse: window.__mq, theme: document.documentElement.dataset.theme };"""
    yield js("""
      window.__mq = [];
      window.__mql = matchMedia('(prefers-color-scheme: dark)');
      __mql.addEventListener('change', (e) => __mq.push(e.matches));
      return true;""")
    bericht.append('Farbschema der Web-Ansicht (GTK „prefer-dark-theme“, Wahl „System“):')
    bericht.append(f'  Start, aus: {(yield js(zustand))}')
    for wert, wort, erwartet in ((True, 'an', 'dark'), (False, 'aus', 'light')):
        gtk.set_property('gtk-application-prefer-dark-theme', wert)
        beginn = time.time()
        # Die Oberfläche hört auf das Ereignis der Medienabfrage (Spec §5.2 Punkt 2).
        try:
            yield from bis(f"document.documentElement.dataset.theme === '{erwartet}'", 15000, 100)
            dauer = f'folgt nach {int((time.time() - beginn) * 1000)} ms ohne Neuladen'
        except RuntimeError:
            dauer = 'folgt nicht innerhalb von 15 s'
            befunde.append(f'Farbschema: die Oberfläche folgt der Meldung „{wort}“ nicht (UI-001/AK2)')
        bericht.append(f'  {wort}: {(yield js(zustand))} – {dauer}')

    # 2. Unschärfe und Schriften
    stuetze = json.loads((yield js("""
      return { 'backdrop-filter': CSS.supports('backdrop-filter', 'blur(20px)'),
               '-webkit-backdrop-filter': CSS.supports('-webkit-backdrop-filter', 'blur(20px)'),
               leiste: getComputedStyle(document.querySelector('nav.tabs')).backdropFilter
                 || getComputedStyle(document.querySelector('nav.tabs')).webkitBackdropFilter };""")))
    bericht.append(f'Unschärfe: {json.dumps(stuetze, ensure_ascii=False)}')
    yield ('js', 'document.fonts.ready.then(() => (window.__fonts = true)); true;')
    yield from bis('window.__fonts')
    schriften = json.loads((yield js("""
      return { geladen: [...document.fonts].filter((f) => f.status === 'loaded').map((f) => f.family),
               inter: document.fonts.check('14px Inter'), manrope: document.fonts.check('800 17px Manrope'),
               mono: document.fonts.check('13px "JetBrains Mono"') };""")))
    bericht.append(f'Schriften: {json.dumps(schriften, ensure_ascii=False)}')

    # 3. das Preset des laufenden Servers wählen, damit der Editor es zeigt
    yield js("""const p = [...document.querySelectorAll('aside.presets button')]
        .find((b) => b.textContent.includes('langer Kontext'));
      if (!p) throw new Error('Preset fehlt in der Leiste'); p.click(); return true;""")
    yield ('warte', 500)

    # 4. Leistung: Bildabstände bei laufendem Terminal mit und ohne Unschärfe
    yield from reiter('Dashboard')
    mit = yield from messe_bilder()
    yield js("""const s = document.createElement('style'); s.id = '__ohne';
      s.textContent = '.float { backdrop-filter: none !important; -webkit-backdrop-filter: none !important; }';
      document.head.append(s); return true;""")
    ohne = yield from messe_bilder()
    yield js("document.getElementById('__ohne').remove(); return true;")
    bericht.append('Bildabstände (ms) auf dem Dashboard, Terminal mit Ausgabe alle 100 ms, 4 s, Xvfb ohne GPU:')
    for name, m in (('mit Unschärfe', mit), ('ohne Unschärfe', ohne)):
        bericht.append(f"  {name}: {m['bilder']} Bilder, Mittel {m['mittel']:.1f}, 95 % {m['p95']:.1f}, "
                       f"größter {m['max']:.1f}, über 50 ms: {m['ueber50']}")

    # 5. Fotos: je Schema, Breite, Ansicht und Dialog
    if NUR_BELEGE:
        return
    for schema, knopf in (('hell', 'Hell'), ('dunkel', 'Dunkel')):
        st.fenster.resize(1440, 1000)
        yield ('warte', 300)
        yield from reiter('Einstellungen')
        yield js(f"return __k({json.dumps(knopf)}, document.querySelector('[data-testid=appearance]'));")
        yield ('warte', 500)
        for breite, hoehe, wort in BREITEN:
            st.fenster.resize(breite, hoehe)
            yield ('warte', 600)
            for beschriftung, kurz in ANSICHTEN:
                name = f'{schema}-{wort}-{kurz}'
                yield from reiter(beschriftung)
                if kurz == 'dashboard':
                    yield from smoke_test()
                yield from pruefe_rand(name)
                yield from foto(name)
            if wort == 'mittel':
                continue
            yield from dialoge(f'{schema}-{wort}')
    # zurück zur Vorgabe
    yield from reiter('Einstellungen')
    yield js("return __k('System', document.querySelector('[data-testid=appearance]'));")
    yield ('warte', 300)


def dialoge(vorsilbe):
    # Parameter: Auswahl des Modells (Menü)
    yield from reiter('Parameter')
    yield js("return __k('Modell wählen');")
    yield ('warte', 400)
    yield from pruefe_rand(f'{vorsilbe}-menue-modell')
    yield from foto(f'{vorsilbe}-menue-modell')
    yield js("return __k('Modell wählen');")
    yield ('warte', 200)
    # Modelle: Ort wählen, Eintrag entfernen
    yield from reiter('Modelle')
    yield js("return __k('Modell hinzufügen');")
    yield from bis("document.querySelector('[role=dialog]')")
    yield ('warte', 600)
    yield from pruefe_rand(f'{vorsilbe}-dialog-ort')
    yield from foto(f'{vorsilbe}-dialog-ort')
    yield from schliesse_dialog()
    yield js("""const e = document.querySelector('[data-testid^=entry-]'); if (e) e.click(); return !!e;""")
    yield ('warte', 400)
    yield js("return __k('Aus dem Katalog entfernen');")
    yield from bis("document.querySelector('[role=alertdialog]')")
    yield ('warte', 300)
    yield from pruefe_rand(f'{vorsilbe}-dialog-entfernen')
    yield from foto(f'{vorsilbe}-dialog-entfernen')
    yield from schliesse_dialog()
    # Rahmen: Rückfrage beim Wechsel des Ziels, während ein Server läuft (UI-006/AK2)
    yield js("""const s = document.querySelector('[data-testid=target] select');
        const o = [...s.options].find((o) => o.value && !o.disabled);
        if (!o) throw new Error('kein anderes Preset zur Wahl');
        s.value = o.value; s.dispatchEvent(new Event('change', { bubbles: true })); return true;""")
    yield from bis("document.querySelector('[role=dialog]')")
    yield ('warte', 300)
    yield from pruefe_rand(f'{vorsilbe}-dialog-ziel')
    yield from foto(f'{vorsilbe}-dialog-ziel')
    yield from schliesse_dialog()
    # Empfehlungen: Rückfrage vor dem Laden (UI-007/AK2)
    yield from reiter('Empfehlungen')
    yield js("return __k('Laden');")
    yield from bis("document.querySelector('[role=dialog]')")
    yield ('warte', 400)
    yield from pruefe_rand(f'{vorsilbe}-dialog-laden')
    yield from foto(f'{vorsilbe}-dialog-laden')
    yield from schliesse_dialog()
    # Engines: Bezug
    yield from reiter('Engines')
    yield js("""const b = [...document.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Beziehen …');
        if (!b) throw new Error('kein Angebot zum Beziehen'); b.click(); return true;""")
    yield from bis("document.querySelector('[role=dialog]')")
    yield ('warte', 1500)
    yield from pruefe_rand(f'{vorsilbe}-dialog-bezug')
    yield from foto(f'{vorsilbe}-dialog-bezug')
    yield from schliesse_dialog()


def main():
    os.makedirs(ZIEL, exist_ok=True)
    for alt in ([] if NUR_BELEGE else os.listdir(ZIEL)):
        if alt.endswith('.png'):
            os.remove(os.path.join(ZIEL, alt))
    try:
        beispieldaten()
    except Exception as e:  # noqa: BLE001
        print(f'FEHLER: Beispieldaten: {e}')
        return 1
    st = Steuerung()
    st.starte(ablauf(st))
    datei = os.path.join(ZIEL, 'belege.txt' if NUR_BELEGE else 'bericht.txt')
    with open(datei, 'w', encoding='utf-8', newline='\n') as f:
        f.write('Bildschirmfotos der Oberfläche (UI-003 AK5), ' + time.strftime('%Y-%m-%d %H:%M') + '\n')
        f.write('\n'.join(bericht) + '\n')
        f.write(f'Fotos: {fotos}\n')
        f.write('Befunde:\n' + ('\n'.join('  ' + b for b in befunde) if befunde else '  keine') + '\n')
    if st.fehler:
        print(f'FEHLER: {st.fehler}')
        return 1
    print('\n'.join(bericht))
    if befunde:
        print('\n'.join('FEHLER: ' + b for b in befunde))
        return 1
    print(f'OK: {fotos} Bildschirmfotos in {ZIEL} (Bericht: {datei})')
    return 0


if __name__ == '__main__':
    sys.exit(main())
