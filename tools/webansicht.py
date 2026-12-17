"""Steuerung einer Web-Ansicht (WebKitGTK) aus Python, gemeinsam für tools/bildschirmfotos.py
und tools/erster-start.py. Ein Ablauf ist ein Generator, der Befehle liefert:

  ('js', <Ausdruck>)   auswerten, Ergebnis als Text (siehe `js`)
  ('warte', <ms>)      warten
  ('lade', <Adresse>)  Seite laden
  ('foto', <Pfad>)     Bild der sichtbaren Fläche als PNG
"""
import time
import traceback

import gi

gi.require_version('Gtk', '3.0')
gi.require_version('WebKit2', '4.1')
from gi.repository import GLib, Gtk, WebKit2  # noqa: E402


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
