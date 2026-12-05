// Anzeigeformate für Speicher und Messwerte.

const GIB = 1024 ** 3;

/** Bytes als GiB mit einer Nachkommastelle, kleine Werte als MiB. */
export function formatBytes(bytes: number): string {
  if (bytes >= GIB) return `${(bytes / GIB).toFixed(1)} GiB`;
  return `${Math.round(bytes / 1024 ** 2)} MiB`;
}

/** Ein Messwert mit Einheit; fehlt er, „nicht verfügbar“ statt Null (RES-003/AK5). */
export function measured(value: number | null | undefined, unit: string, digits = 0): string {
  return value === null || value === undefined ? 'nicht verfügbar' : `${value.toFixed(digits)} ${unit}`;
}
