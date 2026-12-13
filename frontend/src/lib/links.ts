// Links in einen neuen Tab (DIST-020/AK4): Im Browser öffnet der Browser sie selbst. Die
// Web-Ansicht der Desktop-App öffnet keine weiteren Fenster; dort übergibt die Oberfläche
// Adressen über HTTP(S) der Hülle, die sie im Standardbrowser des Systems öffnet.

/**
 * Fängt Klicks auf `a[target="_blank"]` ab und reicht die Adresse an `open` weiter. Ohne
 * `open` (Browser) bleibt alles beim Alten. Gibt eine Funktion zum Abmelden zurück.
 */
export function externalLinks(root: Document, open: ((url: string) => unknown) | undefined): () => void {
  if (!open) return () => {};
  const onClick = (ev: MouseEvent) => {
    if (ev.defaultPrevented || ev.button !== 0) return;
    const link = (ev.target as Element | null)?.closest?.('a[target="_blank"]');
    if (!(link instanceof HTMLAnchorElement)) return;
    if (!/^https?:\/\//i.test(link.href)) return;
    ev.preventDefault();
    open(link.href);
  };
  root.addEventListener('click', onClick);
  return () => root.removeEventListener('click', onClick);
}
