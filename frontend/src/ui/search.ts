// Treffer der Suche (UI-012/AK4), ohne Darstellung.
export interface Hit {
  group: string;
  title: string;
  detail: string;
  /** weitere Suchwörter, die nicht angezeigt werden */
  words: string;
}

/**
 * Jedes Wort der Eingabe muss vorkommen. Innerhalb einer Gruppe stehen Titel, die mit der
 * Eingabe beginnen, vor solchen, die sie enthalten; Treffer nur in den Suchwörtern zuletzt.
 * Die Gruppen behalten ihre Reihenfolge. Ohne Eingabe: je Gruppe die ersten.
 */
export function hits<T extends Hit>(rows: T[], query: string, perGroup = 6): T[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const groups = [...new Set(rows.map((r) => r.group))];
  const rank = (r: T): number => {
    const title = r.title.toLowerCase();
    const shown = `${title} ${r.detail.toLowerCase()}`;
    const any = `${shown} ${r.words.toLowerCase()}`;
    if (!words.every((w) => any.includes(w))) return -1;
    if (title.startsWith(words[0])) return 0;
    return words.every((w) => shown.includes(w)) ? 1 : 2;
  };
  return groups.flatMap((g) => {
    const own = rows.filter((r) => r.group === g);
    if (!words.length) return own.slice(0, perGroup);
    return own
      .map((r) => [rank(r), r] as const)
      .filter(([n]) => n >= 0)
      .sort((a, b) => a[0] - b[0])
      .slice(0, perGroup * 2)
      .map(([, r]) => r);
  });
}
