// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import ParamRow from './ParamRow.svelte';
import type { ParamDef } from '../lib/types';

const def: ParamDef = {
  name: '--max-model-len',
  aliases: ['-mml'],
  value_type: { kind: 'integer' },
  default: 8192,
  help: 'Höchste Kontextlänge (Tokens).\nUnverändert aus der Engine: *kein* Markdown.',
  deprecated: true,
};

function setup(set = true) {
  const onchange = vi.fn();
  const onreset = vi.fn();
  render(ParamRow, { def, isNew: false, set, value: set ? 4096 : undefined, onchange, onreset });
  return { onchange, onreset };
}

describe('Parameterzeile', () => {
  it('FLAG-004/AK1: Hilfetext der Engine erscheint wörtlich – im ?-Popover', async () => {
    setup();
    expect(screen.queryByText(def.help, { normalizer: (s) => s })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Erklärung zu --max-model-len' }));
    expect(screen.getByText(def.help, { normalizer: (s) => s })).toBeTruthy();
  });

  it('E-052: kompakte Karte mit lesbarem Namen, Original-Flag und Ein-Satz-Zusammenfassung', () => {
    setup();
    expect(screen.getByText('Max Model Len')).toBeTruthy();
    expect(screen.getByRole('button', { name: '--max-model-len' })).toBeTruthy();
    expect(screen.getByText('Höchste Kontextlänge (Tokens).')).toBeTruthy();
  });

  it('E-052: Popover nennt Beispiele, Standard und aktuellen Wert, keine erfundene Empfehlung', async () => {
    setup();
    await fireEvent.click(screen.getByRole('button', { name: 'Erklärung zu --max-model-len' }));
    expect(screen.getByText('Was es bewirkt')).toBeTruthy();
    expect(screen.getByText('16384')).toBeTruthy();
    expect(screen.getByText(/Keine Empfehlung hinterlegt/)).toBeTruthy();
    expect(screen.queryByText(/empfohlen:/i)).toBeNull();
  });

  it('E-053: Popover ist in Abschnitte gegliedert: Blick, Verwendung mit Hinweisen, Vergleich, Hinweise', async () => {
    setup();
    await fireEvent.click(screen.getByRole('button', { name: 'Erklärung zu --max-model-len' }));
    expect(screen.getByText('Auf einen Blick')).toBeTruthy();
    expect(screen.getByText('Ganzzahl')).toBeTruthy();
    expect(screen.getByText('gesetzt, weicht vom Standard ab · veraltet')).toBeTruthy();
    expect(screen.getByText('So wird es verwendet')).toBeTruthy();
    expect(screen.getByText('Eine Ganzzahl eingeben; ein leeres Feld lässt den Standard der Engine gelten.')).toBeTruthy();
    expect(screen.getByText(/doppelt so groß wie der Standard/)).toBeTruthy();
    expect(screen.getByText('Standard & aktueller Wert')).toBeTruthy();
    expect(screen.getByText(/Der aktuelle Wert weicht vom Standard ab/)).toBeTruthy();
    expect(screen.getByText('Hinweise')).toBeTruthy();
    expect(screen.getByText('Dieses Flag ist veraltet (Markierung der Engine).')).toBeTruthy();
    expect(screen.queryByText('Gebrauchsfall')).toBeNull();
  });

  it('E-053: Gebrauchsfall erscheint nur mit Kontext; Absätze bleiben wörtlich', async () => {
    render(ParamRow, {
      def: { ...def, deprecated: false, help: 'Erster Absatz.\n\nZweiter Absatz.' },
      isNew: false,
      set: true,
      value: 4096,
      onchange: vi.fn(),
      onreset: vi.fn(),
      contextTitle: 'Kontext & Gedächtnis',
      contextHint: 'Wie viel Text das Modell gleichzeitig im Blick behält.',
    });
    await fireEvent.click(screen.getByRole('button', { name: 'Erklärung zu --max-model-len' }));
    expect(screen.getByText('Gebrauchsfall')).toBeTruthy();
    expect(screen.getByText('Kontext & Gedächtnis')).toBeTruthy();
    expect(screen.getByText('Wie viel Text das Modell gleichzeitig im Blick behält.')).toBeTruthy();
    expect(screen.getAllByText('Erster Absatz.')).toHaveLength(2);
    expect(screen.getByText('Zweiter Absatz.')).toBeTruthy();
  });

  it('E-053: ungesetztes Flag nennt Standard-Gültigkeit und Aliasse', async () => {
    setup(false);
    await fireEvent.click(screen.getByRole('button', { name: 'Erklärung zu --max-model-len' }));
    expect(screen.getByText(/nicht gesetzt – der Standard gilt/)).toBeTruthy();
    expect(screen.getByText('Es gilt der Standard der Engine, solange das Feld leer bleibt.')).toBeTruthy();
    expect(screen.getAllByText('-mml')).toHaveLength(2);
  });

  it('E-052: Popover schließt über ×, Esc und Klick von außen; aria-expanded wechselt', async () => {
    setup();
    const btn = screen.getByRole('button', { name: 'Erklärung zu --max-model-len' });
    expect(btn.getAttribute('aria-expanded')).toBe('false');
    await fireEvent.click(btn);
    expect(btn.getAttribute('aria-expanded')).toBe('true');
    await fireEvent.click(screen.getByRole('button', { name: 'Erklärung schließen' }));
    expect(screen.queryByText('Was es bewirkt')).toBeNull();
    await fireEvent.click(btn);
    await fireEvent.keyDown(window, { key: 'Escape' });
    expect(screen.queryByText('Was es bewirkt')).toBeNull();
    await fireEvent.click(btn);
    await fireEvent.mouseDown(document.body);
    await fireEvent.click(document.body);
    expect(screen.queryByText('Was es bewirkt')).toBeNull();
  });

  it('FLAG-004/AK2: exakter Flag-Name sichtbar und kopierbar', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
    setup();
    await fireEvent.click(screen.getByRole('button', { name: '--max-model-len' }));
    expect(writeText).toHaveBeenCalledWith('--max-model-len');
  });

  it('FLAG-004/AK3: veraltete Flags sind markiert; Standardwert sichtbar', () => {
    setup();
    expect(screen.getByText('veraltet')).toBeTruthy();
    expect(screen.getByText('8192')).toBeTruthy();
  });

  it('FLAG-002/AK3: jedes Bedienelement hat „auf Standard zurücksetzen"', async () => {
    const { onreset } = setup();
    await fireEvent.click(screen.getByTitle('auf Standard zurücksetzen'));
    expect(onreset).toHaveBeenCalledOnce();
  });

  it('FLAG-002/AK2: fehlerhafte Eingabe wird markiert und nicht übernommen', async () => {
    const { onchange } = setup();
    const input = screen.getByDisplayValue('4096');
    await fireEvent.input(input, { target: { value: '12.5' } });
    await fireEvent.change(input);
    expect(onchange).not.toHaveBeenCalled();
    expect(screen.getByText(/Ganzzahl erwartet/)).toBeTruthy();
  });
});

describe('Geheime Werte in der Parameterzeile', () => {
  it('FLAG-011/AK1: Ein Verweis erscheint als Platzhalter, nie als Wert', () => {
    render(ParamRow, {
      def: { ...def, value_type: { kind: 'string' }, deprecated: false },
      isNew: false,
      set: true,
      value: { $secret: 'api_key' },
      onchange: vi.fn(),
      onreset: vi.fn(),
    });
    expect(screen.getByText('‹geheim:api_key›')).toBeTruthy();
    expect(screen.queryByDisplayValue(/api_key/)).toBeNull();
  });
});

describe('Geänderter Wert', () => {
  it('UI-004/AK4: ein geänderter Wert trägt neben der Farbe den Text „geändert“', () => {
    setup(true);
    expect(screen.getByText('geändert')).toBeTruthy();
  });

  it('UI-004/AK4: ein nicht gesetzter Wert trägt keine Marke', () => {
    setup(false);
    expect(screen.queryByText('geändert')).toBeNull();
  });
});
