# E-043 — Bedienkonzept: ein Steckplatz, eine Hervorhebung

- **Datum:** 17.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** Claude (freie Hand durch den Auftraggeber)
- **Betrifft:** UI-012, UI-013; Spec v1.13

## Anlass

Die bisherige Startseite zeigt bis zu neun gleichwertige Kacheln, den Zustand des Servers an drei Stellen und Aktionen des Modell-Endpunkts auf Start, Verlauf und Einstellungen verteilt. Jede Zeile trägt drei bis vier gleich laute Schaltflächen.

## Entscheidung

- Das Bedienkonzept folgt der Tatsache, dass höchstens ein Modell geladen ist: Es gibt genau einen **Steckplatz**. Er steht in jeder Ansicht an derselben Stelle der Leiste.
- Der Verlauf Koralle–Pink aus dem Beispielbild markiert ausschließlich, was geladen ist: die große Karte auf Start, den Steckplatz, den jüngsten Messwert. Er schmückt nichts anderes.
- Fünf Ziele in der Leiste: Start, Server, Templates, Modelle, Engines; die Einstellungen stehen abgesetzt. Der Server bekommt eine eigene Ansicht, weil Terminal, Testanfrage und Ereignisse beim Beobachten und bei der Fehlersuche zusammengehören.
- Je Zeile und Karte gibt es eine sichtbare Hauptaktion, der Rest liegt im Menü „…“.
- Ein geänderter Entwurf eines Templates überlebt den Wechsel der Ansicht und meldet sich mit einer Leiste „Ungespeicherte Änderungen“.
- Auf dem hellen Verlauf steht dunkle Schrift, anders als im Beispielbild: Weiß erreicht dort nur rund 3 zu 1, gefordert sind 4,5 zu 1 (UI-004).
- Schaltflächen sind flache Pillen. Ihr Unterschied zu Anzeigen ergibt sich aus Form, Füllung und Zustand, nicht mehr aus Tiefe (UI-002 gilt nur für die bisherige Oberfläche).

## Begründung

Quellen der Recherche stehen in Spec v1.13 §2. Entscheidend waren: Seltenes auf eine zweite Ebene (Nielsen Norman Group), Seitenleiste mit drei bis sieben Zielen samt Beschriftung (Material Design), Speicherleiste bei Formularen (Shopify, Grafana), Suche mit Filter „geändert“ und Gliederung bei sehr vielen Einstellungen (Visual Studio Code).

## Verworfene Alternativen

- **Zustandsfarbe für jede Engine oder jedes Modell:** Farbe hätte dann zwei Bedeutungen.
- **Leiste nur aus Symbolen wie im Beispielbild:** Ohne Beschriftung muss man die Ziele lernen.
- **Server als Teil von Start:** Das Terminal bekommt dort entweder zu wenig Platz oder verdrängt die Modellnamen.

## Folgen

Wer die Farben ändert, prüft sie mit `frontend/src/lib/palette.test.ts` für beide Schemata. Eine neue Ansicht braucht einen Platz unter den sechs Zielen; ein siebtes Ziel ist nicht vorgesehen.
