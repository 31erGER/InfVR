# Leistung: Server-Modus und Desktop-App

Erzeugt von `tools/leistung-server.sh` am 13.12.2026 16:04 (DIST-020/AK3, DIST-006). Beide Messungen
unter Xvfb ohne GPU auf demselben Rechner; die Desktop-App aus `tools/package.ps1` (`dist/leistung.txt`),
der Server-Modus aus dem Archiv `infvr-server-0.1.0-x86_64-linux.tar.gz` mit WebKitGTK als Browser, einmal eingestellt wie die
Web-Ansicht der Hülle (ohne Hardwarebeschleunigung, ohne DMA-BUF-Renderer, Cache für Dokumente), einmal mit den
Vorgaben von WebKitGTK wie ein gewöhnlicher Browser. Im Server-Modus läuft der Browser schon; gemessen wird ab
dem Start von `infvr-server`.

| Größe | Desktop-App | Server-Modus, Browser wie die Hülle | Server-Modus, Browser mit Vorgaben |
|---|---|---|---|
| DIST-006/AK3 Start bis zur bedienbaren Oberfläche | 0.90 s (Grenze 3 s, Kaltstart mit Dienst) | 0.24 s (Grenze 3 s, Kaltstart mit Dienst, Browser läuft schon) | 0.29 s (Grenze 3 s, Kaltstart mit Dienst, Browser läuft schon) |
| Speicher | Oberfläche 217 MB + Dienst 7 MB PSS (RSS-Summe 385 MB) – infvr 79 MB, WebKitNetworkPr 22 MB, WebKitWebProces 115 MB, infvr-daemon 7 MB | Oberfläche im Browser 143 MB + Server mit Dienst 9 MB PSS – infvr-server 9 MB, WebKitWebProces 114 MB, WebKitNetworkPr 28 MB | Oberfläche im Browser 379 MB + Server mit Dienst 8 MB PSS – infvr-server 8 MB, WebKitWebProces 350 MB, WebKitNetworkPr 29 MB |
| RES-001/AK2 Wachstum durch Ausgabe | +39 MB nach 200 000 Zeilen, danach Spitze +0 MB über drei weitere Fluten (Grenze 80 MB, Schwankung 30 MB; Grundbedarf 224 MB PSS) | +27 MB nach 200 000 Zeilen, danach Spitze +7 MB über drei weitere Fluten (Grenze 80 MB, Schwankung 30 MB; Grundbedarf 151 MB PSS) | +29 MB nach 200 000 Zeilen, danach Spitze +7 MB über drei weitere Fluten (Grenze 80 MB, Schwankung 30 MB; Grundbedarf 389 MB PSS) |

**Einordnung.** Dienst und Server brauchen in beiden Wegen wenige MB; den Speicher bestimmt die Web-Ansicht, und
deren Bedarf hängt an den Einstellungen des Browsers: Eingestellt wie die Hülle braucht der Web-Prozess im
Server-Modus etwa so viel wie in der Desktop-App, mit den Vorgaben von WebKitGTK ein Mehrfaches. Die Desktop-App
zählt dazu ihr eigenes Programm (`infvr`, GTK und Tauri), dem im Server-Modus das Programm des Browsers
entspricht, das hier nicht mitgezählt ist. Was eine native Anwendung über die Hülle hinaus bringen müsste, entscheidet
sich damit an der Web-Ansicht, nicht am Dienst (DIST-020, Details).

Die Werte der Kernlogik (Suche, Schema aus dem Zwischenspeicher, Bündelung der Ausgabe) hängen nicht vom Weg ab;
sie stehen in `dist/leistung.txt` (`tools/leistung.ps1`).
