// Neue oder bisherige Oberfläche (UI-011, Spec v1.13 §6).
//
// Maßgeblich ist die Wahl beim Dienst. Gemerkt wird sie zusätzlich im Speicher der
// Web-Ansicht, damit `public/theme-init.js` das Attribut `data-ui` am Wurzelelement vor dem
// ersten Zeichnen setzt (UI-011/AK4). Alle Regeln der neuen Gestaltung hängen an diesem
// Attribut (ui.css).
import type { Interface } from './types';

/** Schlüssel im Speicher der Web-Ansicht; derselbe steht in `public/theme-init.js`. */
export const STORAGE_UI = 'infvr.interface';

export function isInterface(value: unknown): value is Interface {
  return value === 'new' || value === 'classic';
}

/** Gemerkte Wahl; `null`, wenn es noch keine gibt. */
export function rememberedInterface(): Interface | null {
  const value = typeof document === 'undefined' ? undefined : document.documentElement.dataset.ui;
  return isInterface(value) ? value : null;
}

/** Wahl anwenden und für den nächsten Start merken. */
export function rememberInterface(value: Interface) {
  if (typeof document === 'undefined') return;
  document.documentElement.dataset.ui = value;
  try {
    window.localStorage?.setItem(STORAGE_UI, value);
  } catch {
    // Speicher voll oder gesperrt: Die Wahl beim Dienst gilt trotzdem.
  }
}
