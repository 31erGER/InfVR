// Ordner der Modelle und Templates (MDL-018, START-003/AK9): Texte zur Prüfung eines Ordners
// und Namen aus Pfaden. Reine Funktionen, testbar ohne Ansicht.
import type { FolderCheck } from './types';

const models = (n: number) => (n === 1 ? '1 Modell' : `${n} Modelle`);

/** Warum ein Ordner nicht übernommen wird; `null`, wenn er taugt (AK1). */
export function folderProblem(c: FolderCheck): string | null {
  switch (c.state) {
    case 'missing':
      return `Den Ordner ${c.path} gibt es nicht.`;
    case 'file':
      return `${c.path} ist eine Datei, kein Ordner.`;
    case 'unreadable':
      return `InfVR darf ${c.path} nicht lesen.`;
    case 'model':
      return 'Das ist ein einzelnes Modell. Gesucht ist der Ordner darüber, in dem alle Modelle liegen.';
    default:
      return null;
  }
}

export interface FolderResult {
  /** Zahl der Modelle, nach Format */
  found: string;
  /** was die gewählte Engine damit anfängt, ohne Wahl je Engine */
  usable: string[];
  /** Einschränkungen */
  notes: string[];
}

/** Was in einem Modellordner liegt und was sich damit anfangen lässt (AK2, AK5). */
export function folderResult(c: FolderCheck, engineId: string | null): FolderResult {
  const formats = [...c.formats].sort((a, b) => b.count - a.count).map((f) => `${f.count} × ${f.title}`);
  const engines = engineId ? c.engines.filter((e) => e.engine_id === engineId) : c.engines;
  const usable = c.found
    ? engines.map((e) => {
        if (e.usable === c.found) return `${e.name} kann ${c.found === 1 ? 'es' : 'alle'} lesen.`;
        const reads = e.reads.length ? ` ${e.name} liest: ${e.reads.join(', ')}.` : '';
        return `${e.name} kann davon ${e.usable || 'keines'} lesen.${reads}`;
      })
    : [];
  const notes: string[] = [];
  if (c.incomplete) notes.push('Die Suche wurde nach 10 Sekunden beendet; es können mehr sein.');
  if (!c.writable) notes.push('InfVR darf hier nicht schreiben: Vorhandene Modelle laufen, Downloads gehen nicht.');
  return {
    found: c.found ? `${models(c.found)} gefunden: ${formats.join(', ')}` : 'Noch keine Modelle in diesem Ordner. Downloads landen hier.',
    usable,
    notes,
  };
}

export const fileName = (path: string) => path.replace(/\/+$/, '').split('/').pop() || path;

/** Lesbarer Name zu einem Pfad oder einer Kennung: nie ein Pfad, ohne Dateiendung (AK9) und Nummer der Teildatei. */
export const displayName = (ref: string) =>
  fileName(ref)
    .replace(/\.(gguf|rad|safetensors)$/i, '')
    .replace(/-\d{5}-of-\d{5}$/, '');

/** Kennung der Form „Anbieter/Modell“ (AK6) */
export const isHubId = (text: string) => /^[\w.-]+\/[\w.-]+$/.test(text) && !text.startsWith('.');
