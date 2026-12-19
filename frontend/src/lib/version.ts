// Darstellung der Projektversion und Bau-Revision in der Oberfläche (DIST-022/AK3).
import type { RunMode, SystemInfo } from './types';

export function modeLabel(mode: RunMode): string {
  switch (mode) {
    case 'server':
      return 'Server-Modus';
    case 'dev':
      return 'Entwicklungsmodus';
    case 'desktop':
      return 'Desktop';
  }
}

/** Kurze Anzeige für Navigationsleiste und Kopfzeile, etwa „v0.2.0“. */
export function shortVersion(info: Pick<SystemInfo, 'version'> | null | undefined): string {
  const v = info?.version?.trim();
  if (!v) return '';
  return v.startsWith('v') ? v : `v${v}`;
}

/** Vollständige Versionszeile für Einstellungen, Tooltip und Kopierfunktion. */
export function fullVersion(info: Pick<SystemInfo, 'version' | 'build' | 'mode' | 'container'> | null | undefined): string {
  const v = info?.version?.trim();
  if (!v) return '';
  const build = info?.build?.trim();
  const parts = [`InfVR ${v}${build ? ` (${build})` : ''}`];
  if (info?.mode) parts.push(modeLabel(info.mode));
  if (info?.container) parts.push('Container');
  return parts.join(' · ');
}
