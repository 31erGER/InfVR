// Terminaltreue Darstellung der Engine-Ausgabe (TERM-002): ANSI-Farben (SGR) als Farbe,
// Wagenrücklauf überschreibt die Zeile, Löschen der Zeile. Die Ansicht hält höchstens
// `maxLines` Zeilen (RES-001).

export interface Span {
  text: string;
  fg?: string;
  bold?: boolean;
}

export type Line = Span[];

const BASIC = ['black', 'red', 'green', 'yellow', 'blue', 'magenta', 'cyan', 'white'];

interface Style {
  fg?: string;
  bold?: boolean;
}

export class TerminalModel {
  private done: Line[] = [];
  private current: Line = [];
  private style: Style = {};
  private pending = '';
  private overwrite = false;

  constructor(private maxLines: number) {}

  setMaxLines(n: number) {
    this.maxLines = Math.max(1, n);
    this.trim();
  }

  clear() {
    this.done = [];
    this.current = [];
    this.style = {};
    this.pending = '';
    this.overwrite = false;
  }

  /** Immer ein neues Array, damit die Ansicht jede Änderung bemerkt. */
  lines(): Line[] {
    return this.current.length ? [...this.done, this.current] : this.done.slice();
  }

  /** Zeilennummern mit Treffer (TERM-003/AK2), ohne Groß-/Kleinschreibung. */
  search(term: string): number[] {
    const needle = term.toLowerCase();
    if (!needle) return [];
    const out: number[] = [];
    this.lines().forEach((line, i) => {
      if (line.map((s) => s.text).join('').toLowerCase().includes(needle)) out.push(i);
    });
    return out;
  }

  write(chunk: string) {
    let data = this.pending + chunk;
    this.pending = '';
    let i = 0;
    let text = '';
    const flush = () => {
      if (text) {
        if (this.overwrite) {
          this.current = [];
          this.overwrite = false;
        }
        const last = this.current[this.current.length - 1];
        if (last && last.fg === this.style.fg && last.bold === this.style.bold) last.text += text;
        else this.current.push({ text, ...this.style });
        text = '';
      }
    };
    while (i < data.length) {
      const c = data[i];
      if (c === '\x1b') {
        const end = this.sequenceEnd(data, i);
        if (end === -1) {
          flush();
          this.pending = data.slice(i);
          return;
        }
        flush();
        this.apply(data.slice(i, end));
        i = end;
        continue;
      }
      if (c === '\n') {
        flush();
        this.overwrite = false;
        this.done.push(this.current);
        this.current = [];
        this.trim();
      } else if (c === '\r') {
        flush();
        if (data[i + 1] === undefined) {
          this.pending = '\r';
          return;
        }
        if (data[i + 1] !== '\n') this.overwrite = true;
      } else if (c >= ' ' || c === '\t') {
        text += c;
      }
      i++;
    }
    flush();
  }

  private trim() {
    const excess = this.done.length - this.maxLines + (this.current.length ? 1 : 0);
    if (excess > 0) this.done.splice(0, excess);
  }

  /** Ende einer Escape-Sequenz oder -1, wenn sie im nächsten Stück weitergeht. */
  private sequenceEnd(data: string, start: number): number {
    const kind = data[start + 1];
    if (kind === undefined) return -1;
    if (kind === '[') {
      for (let j = start + 2; j < data.length; j++) {
        const code = data.charCodeAt(j);
        if (code >= 0x40 && code <= 0x7e) return j + 1;
      }
      return -1;
    }
    if (kind === ']') {
      for (let j = start + 2; j < data.length; j++) {
        if (data[j] === '\x07') return j + 1;
        if (data[j] === '\x1b' && data[j + 1] === '\\') return j + 2;
      }
      return -1;
    }
    return start + 2;
  }

  private apply(seq: string) {
    if (!seq.startsWith('\x1b[')) return;
    const final = seq[seq.length - 1];
    const params = seq.slice(2, -1);
    if (final === 'K') {
      if (params === '2') this.current = [];
      return;
    }
    if (final !== 'm') return;
    const codes = params === '' ? [0] : params.split(';').map((p) => Number(p) || 0);
    for (let k = 0; k < codes.length; k++) {
      const n = codes[k];
      if (n === 0) this.style = {};
      else if (n === 1) this.style = { ...this.style, bold: true };
      else if (n === 22) this.style = { ...this.style, bold: undefined };
      else if (n >= 30 && n <= 37) this.style = { ...this.style, fg: BASIC[n - 30] };
      else if (n >= 90 && n <= 97) this.style = { ...this.style, fg: `bright-${BASIC[n - 90]}` };
      else if (n === 39) this.style = { ...this.style, fg: undefined };
      else if (n === 38 && codes[k + 1] === 5) {
        this.style = { ...this.style, fg: `c${codes[k + 2]}` };
        k += 2;
      }
    }
    if (this.style.bold === undefined) delete this.style.bold;
    if (this.style.fg === undefined) delete this.style.fg;
  }
}

/**
 * Zeilenbereich [erste, letzte) des sichtbaren Ausschnitts mit Puffer; gezeichnet wird nur
 * dieser (TERM-003/AK3).
 */
export function visibleRange(scrollTop: number, height: number, row: number, total: number, overscan: number): [number, number] {
  const first = Math.min(total, Math.max(0, Math.floor(scrollTop / row) - overscan));
  const last = Math.min(total, Math.ceil((scrollTop + height) / row) + overscan);
  return [first, Math.max(first, last)];
}

/** Am Ende (innerhalb einer Zeile) folgt die Ansicht neuer Ausgabe, sonst hält sie (TERM-003/AK1). */
export function followsEnd(scrollTop: number, clientHeight: number, scrollHeight: number, row: number): boolean {
  return scrollTop + clientHeight >= scrollHeight - row;
}
