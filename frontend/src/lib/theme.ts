// Helles und dunkles Farbschema (UI-001, Spec v1.7 §5.2).
//
// Das wirksame Schema steht als `data-theme` am Wurzelelement; ein Wechsel setzt nur dieses
// Attribut, keine Ansicht wird neu aufgebaut (UI-001/AK3). Wahl und wirksames Schema stehen
// zusätzlich im Speicher der Web-Ansicht, damit `public/theme-init.js` das Attribut vor dem
// ersten Zeichnen setzen kann (UI-001/AK5). Maßgeblich ist die Wahl beim Dienst (UI-001/AK4).
import type { Appearance } from './types';

export type Theme = 'light' | 'dark';

/** Schlüssel im Speicher der Web-Ansicht; dieselben stehen in `public/theme-init.js`. */
export const STORAGE_CHOICE = 'infvr.appearance';
export const STORAGE_THEME = 'infvr.theme';

type MatchMedia = (query: string) => MediaQueryList;

const DARK = '(prefers-color-scheme: dark)';
const LIGHT = '(prefers-color-scheme: light)';

/** Farbschema, das das System meldet; `null`, wenn es keines meldet. */
export function systemReport(matchMedia: MatchMedia | undefined): Theme | null {
  if (typeof matchMedia !== 'function') return null;
  if (matchMedia(DARK).matches) return 'dark';
  if (matchMedia(LIGHT).matches) return 'light';
  return null;
}

/** Wirksames Schema: eine feste Wahl gilt; bei „System“ die Meldung, ohne Meldung dunkel. */
export function effectiveTheme(choice: Appearance, system: Theme | null): Theme {
  if (choice === 'light' || choice === 'dark') return choice;
  return system ?? 'dark';
}

export function isAppearance(value: unknown): value is Appearance {
  return value === 'system' || value === 'light' || value === 'dark';
}

export class ThemeController {
  choice: Appearance = 'system';
  theme: Theme = 'dark';
  /** Meldet das System ein Farbschema? Sonst zeigt „System“ dunkel (UI-001 Details). */
  reported = false;
  /** wird nach jedem Anwenden gerufen, auch bei einer Änderung der Meldung */
  onApply: ((c: ThemeController) => void) | null = null;
  private queries: MediaQueryList[] = [];
  private readonly onChange = () => this.apply();

  constructor(
    private readonly doc: Document,
    private readonly storage: Storage | undefined,
    private readonly matchMedia: MatchMedia | undefined,
  ) {
    const stored = this.read(STORAGE_CHOICE);
    if (isAppearance(stored)) this.choice = stored;
    // UI-001/AK2: Änderungen der Meldung wirken ohne Neuladen.
    if (typeof matchMedia === 'function') {
      for (const q of [DARK, LIGHT]) {
        const list = matchMedia(q);
        list.addEventListener?.('change', this.onChange);
        this.queries.push(list);
      }
    }
    this.apply();
  }

  setChoice(choice: Appearance) {
    this.choice = choice;
    this.apply();
  }

  apply() {
    const report = systemReport(this.matchMedia);
    this.reported = report !== null;
    this.theme = effectiveTheme(this.choice, report);
    this.doc.documentElement.dataset.theme = this.theme;
    this.write(STORAGE_CHOICE, this.choice);
    this.write(STORAGE_THEME, this.theme);
    this.onApply?.(this);
  }

  dispose() {
    for (const q of this.queries) q.removeEventListener?.('change', this.onChange);
    this.queries = [];
  }

  private read(key: string): string | null {
    try {
      return this.storage?.getItem(key) ?? null;
    } catch {
      return null;
    }
  }

  private write(key: string, value: string) {
    try {
      this.storage?.setItem(key, value);
    } catch {
      // Speicher voll oder gesperrt: Die Wahl beim Dienst gilt trotzdem.
    }
  }
}

/** Steuerung für das Fenster der Oberfläche; `null` außerhalb eines Browsers. */
export function browserThemeController(): ThemeController | null {
  if (typeof document === 'undefined' || typeof window === 'undefined') return null;
  let storage: Storage | undefined;
  try {
    storage = window.localStorage ?? undefined;
  } catch {
    storage = undefined;
  }
  const mm = typeof window.matchMedia === 'function' ? window.matchMedia.bind(window) : undefined;
  return new ThemeController(document, storage, mm);
}
