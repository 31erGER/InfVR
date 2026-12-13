// Hilfsprogramm der Pi-Schleife (DEV-006/AK4, Spec v1.8 §4.1); läuft mit Node in
// tools/pi-lauf.sh. Keine Abhängigkeiten außer Node selbst.
//
//   node pi-schleife.mjs aufzeichnen <port> <zielport> <ordner>
//       Durchreichender Aufzeichner an 127.0.0.1:<port> vor dem Modell-Endpunkt: legt jeden
//       Körper an …/chat/completions und …/completions als <ordner>/NNNN.json ab, so wie Pi ihn
//       sendet, und reicht Anfrage und Antwort unverändert und gestreamt durch.
//   node pi-schleife.mjs vergleichen <ordner-client> <ordner-engine> <name-client> <name-engine>
//       Je Anfrage: Bei der Engine ist der Körper bis auf das Feld „model“ unverändert
//       angekommen; „model“ ist beim Client der feste Name, bei der Engine der des Presets.
//       Ausgabe: eine Zeile je Anfrage; bei Abweichung Exit-Code 1.
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { isDeepStrictEqual } from 'node:util';

const [befehl, ...rest] = process.argv.slice(2);

function aufzeichnen(port, ziel, ordner) {
    fs.mkdirSync(ordner, { recursive: true });
    let n = 0;
    http.createServer((req, res) => {
        const teile = [];
        req.on('data', (t) => teile.push(t));
        req.on('end', () => {
            const koerper = Buffer.concat(teile);
            if (req.method === 'POST' && /\/(chat\/)?completions$/.test(req.url)) {
                fs.writeFileSync(path.join(ordner, `${String(n++).padStart(4, '0')}.json`), koerper);
            }
            const kopf = { ...req.headers, host: `127.0.0.1:${ziel}` };
            const weiter = http.request(
                { host: '127.0.0.1', port: ziel, method: req.method, path: req.url, headers: kopf },
                (antwort) => {
                    res.writeHead(antwort.statusCode, antwort.headers);
                    antwort.pipe(res);
                },
            );
            weiter.on('error', (e) => {
                res.writeHead(502, { 'content-type': 'text/plain' });
                res.end(`Aufzeichner: ${e.message}`);
            });
            weiter.end(koerper);
        });
    }).listen(port, '127.0.0.1');
}

function koerper(ordner) {
    return fs.readdirSync(ordner).filter((d) => d.endsWith('.json')).sort()
        .map((d) => JSON.parse(fs.readFileSync(path.join(ordner, d), 'utf8')));
}

function vergleichen(client, engine, nameClient, nameEngine) {
    const c = koerper(client);
    const e = koerper(engine);
    let fehler = 0;
    if (c.length !== e.length) {
        console.log(`FEHLER: ${c.length} Anfragen von Pi, ${e.length} bei der Engine`);
        process.exit(1);
    }
    c.forEach((gesendet, i) => {
        const angekommen = e[i];
        const ohne = (k) => { const { model, ...r } = k; return r; };
        if (gesendet.model !== nameClient || angekommen.model !== nameEngine) {
            console.log(`FEHLER: Anfrage ${i + 1}: model „${gesendet.model}“ → „${angekommen.model}“, erwartet „${nameClient}“ → „${nameEngine}“`);
            fehler++;
        } else if (!isDeepStrictEqual(ohne(gesendet), ohne(angekommen))) {
            const felder = [...new Set([...Object.keys(gesendet), ...Object.keys(angekommen)])]
                .filter((k) => k !== 'model' && !isDeepStrictEqual(gesendet[k], angekommen[k]));
            console.log(`FEHLER: Anfrage ${i + 1}: verändert angekommen: ${felder.join(', ')}`);
            fehler++;
        } else {
            console.log(`Anfrage ${i + 1}: bis auf model unverändert (${Object.keys(gesendet).sort().join(', ')})`);
        }
    });
    process.exit(fehler ? 1 : 0);
}

switch (befehl) {
    case 'aufzeichnen': aufzeichnen(Number(rest[0]), Number(rest[1]), rest[2]); break;
    case 'vergleichen': vergleichen(...rest); break;
    default:
        console.log('Aufruf: node pi-schleife.mjs aufzeichnen <port> <zielport> <ordner> | vergleichen <client> <engine> <name-client> <name-engine>');
        process.exit(2);
}
