// Ersteinrichtung (START-003): drei Schritte bis zum ersten laufenden Server. Sie ist kein
// eigener Modus, sondern führt in die vorhandenen Ansichten und hakt ab, was vorliegt.
import type { CatalogList, EngineInstallation, PresetGroup, SetupGuide, SystemInfo } from './types';

export type SetupTab = 'engines' | 'models' | 'editor';

export interface SetupStep {
  id: 'engine' | 'models' | 'preset';
  title: string;
  /** ein Satz: was in der Ansicht zu tun ist */
  text: string;
  /** Beschriftung der Schaltfläche, die in die Ansicht führt (AK2) */
  action: string;
  tab: SetupTab;
  done: boolean;
}

/**
 * Die drei Schritte. Ein Schritt gilt als erledigt, sobald sein Ergebnis vorliegt – gleich
 * auf welchem Weg es entstand (AK1).
 */
export function setupSteps(
  engines: EngineInstallation[],
  catalog: CatalogList | null,
  presets: PresetGroup[],
): SetupStep[] {
  return [
    {
      id: 'engine',
      title: 'Engine',
      text: 'Eine Engine über die App beziehen oder eine vorhandene Installation registrieren.',
      action: 'Zu den Engines',
      tab: 'engines',
      done: engines.length > 0,
    },
    {
      id: 'models',
      title: 'Modelle',
      text: 'Einen Modellordner als Quelle hinterlegen oder ein einzelnes Modell aufnehmen.',
      action: 'Zu den Modellen',
      tab: 'models',
      done: (catalog?.items.length ?? 0) > 0,
    },
    {
      id: 'preset',
      title: 'Erstes Preset',
      text: 'Ein Preset anlegen, das Modell wählen, speichern und starten.',
      action: 'Preset anlegen',
      tab: 'editor',
      done: presets.some((g) => g.presets.length > 0),
    },
  ];
}

/** `guide`: führt anstelle des leeren Dashboards; `list`: kleine Liste auf dem Dashboard. */
export type SetupView = 'guide' | 'list' | 'none';

/**
 * Was das Dashboard zeigt (AK3): Ohne Engine führt die Ersteinrichtung, bis der Benutzer
 * sie überspringt. Danach bleiben die Schritte als Liste, bis alle erledigt sind oder der
 * Benutzer sie ausblendet.
 */
export function setupView(setting: SetupGuide, steps: SetupStep[]): SetupView {
  if (setting === 'hidden' || steps.every((s) => s.done)) return 'none';
  if (setting === 'guide' && !steps.find((s) => s.id === 'engine')?.done) return 'guide';
  return 'list';
}

/**
 * Im Container (AK5): die eingehängten Modellordner und wie weitere eingehängt werden.
 * Außerhalb eines Containers `null`.
 */
export function mountHint(info: SystemInfo | null): { mounts: string; more: string } | null {
  if (!info?.container) return null;
  const mounts = info.model_mounts.length
    ? info.model_mounts.map((m) => (m.empty ? `${m.path} (leer)` : m.path)).join(', ')
    : `noch keiner unter ${info.model_root}`;
  return {
    mounts: `Im Container eingehängt: ${mounts}.`,
    more: `Weitere Ordner des Rechners kommen über die Compose-Datei dazu: INFVR_MODELLE in der Datei .env auf den Ordner setzen und den Container neu starten; er erscheint nur lesend unter ${info.model_root}.`,
  };
}
