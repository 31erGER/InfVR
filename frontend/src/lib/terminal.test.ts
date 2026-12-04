import { describe, expect, it } from 'vitest';
import { TerminalModel, followsEnd, visibleRange } from './terminal';

const text = (m: TerminalModel) => m.lines().map((l) => l.map((s) => s.text).join(''));

describe('TERM-002 terminaltreue Darstellung', () => {
  it('TERM-002/AK3: ANSI-Farbcodes werden zu Farbe, nicht zu Steuerzeichen', () => {
    const m = new TerminalModel(100);
    m.write('\x1b[32mINFO\x1b[0m bereit\n');
    const [line] = m.lines();
    expect(line.map((s) => s.text).join('')).toBe('INFO bereit');
    expect(line[0]).toMatchObject({ text: 'INFO', fg: 'green' });
    expect(line[1].fg).toBeUndefined();
  });

  it('TERM-002/AK2: Wagenrücklauf überschreibt die Zeile (Fortschrittsbalken)', () => {
    const m = new TerminalModel(100);
    m.write('Laden:  10%|#');
    m.write('\rLaden:  50%|#####');
    m.write('\rLaden: 100%|##########|\n');
    expect(text(m)).toEqual(['Laden: 100%|##########|']);
  });

  it('CRLF bleibt ein normaler Zeilenumbruch', () => {
    const m = new TerminalModel(100);
    m.write('a\r\nb\r\n');
    expect(text(m)).toEqual(['a', 'b']);
  });

  it('Stücke dürfen Escape-Sequenzen zerteilen', () => {
    const m = new TerminalModel(100);
    m.write('\x1b[3');
    m.write('1mrot\x1b[');
    m.write('0m\n');
    expect(m.lines()[0][0]).toMatchObject({ text: 'rot', fg: 'red' });
  });

  it('Fett, helle Farben, 256 Farben, Löschen der Zeile', () => {
    const m = new TerminalModel(100);
    m.write('\x1b[1;93mWARN\x1b[0m \x1b[38;5;196mx\x1b[0m\n');
    m.write('weg\x1b[2Kneu\n');
    const [a, b] = m.lines();
    expect(a[0]).toMatchObject({ text: 'WARN', fg: 'bright-yellow', bold: true });
    expect(a[2]).toMatchObject({ text: 'x', fg: 'c196' });
    expect(b.map((s) => s.text).join('')).toBe('neu');
  });

  it('RES-001: höchstens n Zeilen in der Ansicht', () => {
    const m = new TerminalModel(3);
    m.write('1\n2\n3\n4\n5\n');
    expect(text(m)).toEqual(['3', '4', '5']);
  });

  it('TERM-003/AK2: Suche findet alle Treffer im Verlauf', () => {
    const m = new TerminalModel(100);
    m.write('ERROR a\nok\nerror b\n');
    expect(m.search('error')).toEqual([0, 2]);
  });
});

describe('TERM-003 Verlauf', () => {
  it('TERM-003/AK3: gezeichnet wird nur der sichtbare Ausschnitt (mit kleinem Puffer)', () => {
    expect(visibleRange(0, 180, 18, 100_000, 5)).toEqual([0, 15]);
    expect(visibleRange(18 * 5000, 180, 18, 100_000, 5)).toEqual([4995, 5015]);
    expect(visibleRange(10_000_000, 180, 18, 100, 5)).toEqual([100, 100]);
  });

  it('TERM-003/AK1: zurückgescrollt hält die Ansicht ihre Position, am Ende folgt sie', () => {
    expect(followsEnd(982, 200, 1200, 18)).toBe(true);
    expect(followsEnd(400, 200, 1200, 18)).toBe(false);
  });
});
