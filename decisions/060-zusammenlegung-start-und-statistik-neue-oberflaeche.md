# E-060 — Zusammenlegung von Start und Statistik in der neuen Oberfläche

- **Datum:** 24.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** pi (Vorschlag)
- **Betrifft:** STAT-004, `frontend/src/ui/StartView.svelte`, `frontend/src/ui/Shell.svelte`, `frontend/src/ui/state.svelte.ts`, `frontend/src/ui/AnalyticsView.svelte`, `frontend/src/ui/Shell.test.ts`, `frontend/src/ui/AnalyticsView.test.ts`

## Anlass

Der Auftraggeber wollte, dass der Reiter „Start" und der Reiter „Statistik" der neuen Oberfläche zu einer Seite zusammengelegt werden, ohne dass Informationen verloren gehen, aber mit einer klaren Gliederung der Informationen (SOF-213, 24.12.2026).

## Entscheidung

- Die neue Oberfläche führt keinen eigenen Eintrag „Statistik" in der Navigation mehr: `VIEWS` listet Start, Server, Templates, Modelle, Engines, Einstellungen.
- Die Statistik (`AnalyticsView`, im Verhalten unverändert) ist auf der Startseite unterhalb der laufenden Zone eingebettet und als Abschnitt mit dem Anker `#statistik` gekennzeichnet; „Alle Statistiken" wechselt nicht die Ansicht, sondern scrollt innerhalb der Seite zu dem Abschnitt.
- Die Reihenfolge auf der Startseite: laufende Zone (Server, Endpunkt, Modell, Anfragen, Verlauf), dann die „Heute"-Karte (24-h-Ausschnitt), dann die Statistik mit eigener Zeitraum- und Modellwahl.
- Die „Heute"-Karte behält ihren unabhängigen Abfrage-Takt über `analytics.summary` (Zeitraum `24h`); ihr Sprung führt auf derselben Seite zur Statistik.
- Die bisherige Oberfläche bleibt unverändert: `ClassicApp` und `Dashboard` behalten die eigene Ansicht „Statistik" in der Navigation und nutzen dieselbe `AnalyticsView`; die gemeinsame `Tab`-Schnittstelle (einschließlich `'analytics'`) bleibt bestehen.
- Es gibt keine Änderung am Dienst, an der Steuerschnittstelle oder am Datenmodell: Beide Ansichten rufen dieselben Befehle `analytics.summary`, `analytics.recent`, `analytics.export` und `analytics.reset` auf.

## Begründung

Die Startseite wird zur einzigen Betriebsseite: Zustand, Tagesbilanz und vollständige Statistik liegen auf einer Seite, ohne Reiterwechsel und ohne Informationsverlust — alle bisherigen Elemente der beiden Reiter sind auf der vereinten Seite erhalten (durch Tests abgesichert). Da die neue Oberfläche die künftige Oberfläche ist (UI-011/AK1, E-042), lohnt sich der Umbau dort; die bisherige Oberfläche bleibt unverändert, bis sie abgelöst wird. Die gemeinsame `AnalyticsView` macht die Einbettung ohne Codeverdopplung möglich.

## Verworfene Alternativen

- **Auch die bisherige Oberfläche zusammenlegen:** Deren „Start" (`Dashboard`) enthält Funktionen ohne Gegenstück in der neuen Oberfläche (Terminal, Smoke-Test, GPUs, aktive Parameter); das wäre ein eigenes, größeres Vorhaben und würde die Vorgabe „nur neue Oberfläche" überschreiten.
- **Eigene Seite „Statistik" ohne Eintrag in der Navigation (nur von Start erreichbar):** Weniger auffindbar, weil Suche und Navigation aus `VIEWS` gespeist sind, und ein zusätzlicher Seitenwechsel, obwohl das Ziel eine einzige Seite ist.
- **Statistik-Elemente direkt in `StartView` nachbauen:** Würde die Logik von Zeitraumwahl, Diagrammen, Spaltenwahl, Export und Zurücksetzen verdoppeln; `AnalyticsView` ist ohne Änderung im Verhalten einbettbar.

## Folgen

- `STAT-004` gilt neu: In der neuen Oberfläche lebt die Statistik auf der Startseite, ohne eigenen Eintrag in der Navigation; in der bisherigen Oberfläche bleibt die eigene Ansicht „Statistik". `req/index.md` wurde neu erzeugt.
- Code: `StartView.svelte` (Einbettung, Abschnitt `#statistik`, Anker-Scroll statt Ansichtswechsel), `state.svelte.ts` (`VIEWS` ohne `analytics`), `Shell.svelte` (kein eigener `analytics`-Ast mehr), angepasste Tests in `Shell.test.ts` und `AnalyticsView.test.ts`.
- Kein Backend-, Dienst- oder Rust-Change.
