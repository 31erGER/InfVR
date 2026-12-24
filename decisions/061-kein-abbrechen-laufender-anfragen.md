# E-061 — Kein Abbrechen laufender Anfragen vor einem Wechsel

- **Datum:** 24.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** pi (Vorschlag)
- **Betrifft:** GW-006/AK1 bis AK3, GW-012/AK3, `crates/core/src/gateway.rs`, `crates/daemon/src/app/gateway.rs`, Einstellungsansichten (klassisch und neu), `docs/installation.md`

## Anlass

Während der Engine eine Anfrage läuft, darf ein Wechsel auf ein anderes Modell die laufende Sitzung nicht unterbrechen: Solange ein Agent oder eine andere Sitzung mit dem geladenen Modell arbeitet, bekommt ein zweiter Client mit anderem Modell einen Fehler („Abarbeitungsfrist abgelaufen“), wenn er nach der alten Regel (GW-006/AK2) ab 60 s abgebrochen wird. Mehrere Sitzungen mit unterschiedlich konfigurierten Modellen dürfen einander nicht unterbrechen (SOF-215, freigegebener Plan vom 24.12.2026).

## Entscheidung

- **Warten statt abbrechen:** Der Wechsel wartet, bis keine laufende Anfrage mehr offen ist — ohne Frist. Erst danach werden der Server beendet und das angefragte Modell gestartet. Laufende Anfragen enden nur, wenn sie zu Ende sind, der Client die Verbindung schließt oder der Stillstandswächter eingreift (GW-022).
- **Nur der Endpunktweg:** Manuelle `server.start`/`server.restart` und ein Wechsel über `gw_switch` bei ausgeschaltetem Endpunkt bleiben ausdrücklich und sofort; an ihnen ändert sich nichts.
- **`gateway_drain_s` veraltet:** Das Feld bleibt in `AppSettings` gespeichert und lesbar, damit bestehende Konfigurationsdateien unverändert laden (`deny_unknown_fields`), wird aber in keiner der beiden Einstellungsansichten mehr angeboten und vom Vermittler nicht beachtet. `SchedConfig` trägt keine Abarbeitungsfrist mehr; `Action::Abort`/`AbortKind::Switch` entfallen.
- **Namenslose Anfragen** während eines Wechsels erhalten weiterhin sofort 503 (GW-006/AK4); sie halten den Wechsel nicht auf.

## Begründung

Die laufende Sitzung ist der Kernzweck: Ein Agent, der gerade antwortet, darf durch einen zweiten Client mit anderem Modell keine Fehlerantwort erhalten. Eine Frist, wie groß sie auch gewählt wäre, würde genau diesen Fall nach Ablauf der Frist unterbrechen. Ein echtes Hängenbleiben ist abgedeckt, ohne eine laufende Antwort zu opfern: Der Stillstandswächter (GW-022) bricht eine Anfrage ab, wenn die Engine ohne GPU-Auslastung keine Daten liefert, und der Client kann jederzeit selbst abschließen.

## Verworfene Alternativen

- **Abarbeitungsfrist beibehalten (früheres Verhalten, Vorgabe 60 s):** Bricht laufende Anfragen ab — genau der zu beseitigende Fehlerfall.
- **Neue, festere Frist als Obergrenze (z. B. 10 Minuten):** Würde lange, aber gesunde Antworten (Großprompte, Reasoning) gleichfalls unterbrechen und die Frist wieder zum Thema machen; das Hängenbleiben ist über GW-022 abgedeckt.
- **Wechsel nur anstoßen, wenn keine Anfrage läuft, sonst ablehnen:** Verändert das Versprechen des Endpunkts (jede Anfrage wird bedient, GW-005/AK4) und schiebt das Problem auf die Clients.

## Folgen

- `GW-006/AK1` und `AK2` gelten neu, `AK3` beschreibt die Verwertung von `gateway_drain_s`; `GW-012/AK3` nennt die Abarbeitungsfrist nicht mehr als einstellbar.
- `req/index.md` wurde neu erzeugt.
- Tests: `GW-006/AK2` als „Warten bis zum Ende“ neu geschrieben (Kern ohne E/A und im Dienst gegen die simulierte Engine, langsame Anfrage läuft zu Ende mit 200, schnelle wartet und kommt danach mit 200); der Stillstandsweg (GW-022) bleibt geprüft.
- Oberfläche: Das Feld fehlt in der klassischen und der neuen Ansicht; `gateway_drain_s` bleibt in gespeicherten Dateien erhalten und wird bei der Ladeprüfung akzeptiert.
