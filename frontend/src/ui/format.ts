// Texte und Zahlen der neuen Oberfläche, ohne Darstellung.
import { isRunning } from '../lib/store.svelte';
import type { EffectiveContext, ServerState } from '../lib/types';

/** Zustand des Steckplatzes (UI-012/AK2) */
export type SlotState = 'empty' | 'loading' | 'ready' | 'stopping' | 'crashed';

export function slotState(s: ServerState): SlotState {
  if (s.state === 'ready' || s.state === 'crashed' || s.state === 'stopping') return s.state;
  return isRunning(s) ? 'loading' : 'empty';
}

export const slotText: Record<SlotState, string> = {
  empty: 'leer',
  loading: 'lädt',
  ready: 'bereit',
  stopping: 'wird beendet',
  crashed: 'abgestürzt',
};

/**
 * Effektive Kontextlänge des laufenden Servers (UI-008/AK6): die gemeldete Länge,
 * nie die Preset-Angabe. Bei mehreren Slots der Wert je Slot, bei unterschiedlichen
 * Längen der Bereich; ohne Meldung der Engine „nicht verfügbar“.
 */
export function contextText(ctx: EffectiveContext | null): string {
  if (!ctx?.available || ctx.min_tokens == null || ctx.max_tokens == null) return 'nicht verfügbar';
  const slots = ctx.slots ?? 1;
  if (ctx.max_tokens === ctx.min_tokens) {
    return slots > 1
      ? `${number(ctx.min_tokens)} Token je Slot (${slots} Slots)`
      : `${number(ctx.min_tokens)} Token`;
  }
  return `${number(ctx.min_tokens)}–${number(ctx.max_tokens)} Token je Slot (${slots} Slots)`;
}

/** Zeit seit einem Zeitpunkt in der größten passenden Einheit, etwa „1 h 12 min“. */
export function since(startedMs: number, nowMs: number): string {
  const s = Math.max(0, Math.floor((nowMs - startedMs) / 1000));
  if (s < 60) return `${s} s`;
  const min = Math.floor(s / 60);
  if (min < 60) return `${min} min`;
  const h = Math.floor(min / 60);
  if (h < 24) return `${h} h ${min % 60} min`;
  return `${Math.floor(h / 24)} d ${h % 24} h`;
}

/** Zahl mit deutschem Trennzeichen; große Werte ohne Nachkommastelle */
export function number(value: number, digits = value >= 100 ? 0 : 1): string {
  return value.toLocaleString('de-DE', { minimumFractionDigits: digits, maximumFractionDigits: digits });
}

/**
 * Punkte einer Linie für eine Fläche `w` × `h`. Die Werte füllen sie von links und wandern
 * danach durch; oben bleibt Luft, damit ein gleichmäßiger Wert nicht am Rand klebt.
 */
export function linePath(values: number[], slots: number, w: number, h: number): string {
  if (values.length < 2) return '';
  const max = lineMax(values);
  const step = w / (slots - 1);
  const pts = values.map((v, i) => [i * step, h - (v / max) * h] as const);
  let d = `M${pts[0][0].toFixed(1)} ${pts[0][1].toFixed(1)}`;
  for (let i = 1; i < pts.length; i++) {
    const [px, py] = pts[i - 1];
    const [x, y] = pts[i];
    const mx = (px + x) / 2;
    d += ` C${mx.toFixed(1)} ${py.toFixed(1)} ${mx.toFixed(1)} ${y.toFixed(1)} ${x.toFixed(1)} ${y.toFixed(1)}`;
  }
  return d;
}

/** Wert am oberen Rand der Linie */
export function lineMax(values: number[]): number {
  return Math.max(...values, 1) * 1.3;
}
