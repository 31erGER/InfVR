// Anzeigeformate für Speicher und Messwerte.

const GIB = 1024 ** 3;

/** Bytes als GiB mit einer Nachkommastelle, kleine Werte als MiB. */
export function formatBytes(bytes: number): string {
  if (bytes >= GIB) return `${(bytes / GIB).toFixed(1)} GiB`;
  if (bytes >= 1024 ** 2) return `${Math.round(bytes / 1024 ** 2)} MiB`;
  if (bytes >= 1024) return `${Math.round(bytes / 1024)} KiB`;
  return `${bytes} B`;
}

/** Zeitpunkt eines Hinweises: heute nur die Uhrzeit mit Sekunden, sonst Datum und Uhrzeit. */
export function formatNoticeTime(atMs: number, nowMs: number = Date.now()): string {
  const at = new Date(atMs);
  const now = new Date(nowMs);
  if (at.toDateString() === now.toDateString()) {
    return at.toLocaleTimeString('de-DE', { hour: '2-digit', minute: '2-digit', second: '2-digit' });
  }
  return at.toLocaleString('de-DE', { dateStyle: 'medium', timeStyle: 'short' });
}

/** Ein Messwert mit Einheit; fehlt er, „nicht verfügbar“ statt Null (RES-003/AK5). */
export function measured(value: number | null | undefined, unit: string, digits = 0): string {
  return value === null || value === undefined ? 'nicht verfügbar' : `${value.toFixed(digits)} ${unit}`;
}
