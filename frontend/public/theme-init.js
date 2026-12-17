// Setzt das Farbschema vor dem ersten Zeichnen (UI-001/AK5, Spec v1.7 §5.2). Eigene Datei
// statt Skript im Seitenquelltext, damit die Inhaltsrichtlinie der Hülle (script-src 'self')
// gilt. Dieselbe Regel wie effectiveTheme() in src/lib/theme.ts; ein Test prüft beide.
// Dazu die gemerkte Wahl der Oberfläche als `data-ui` (UI-011/AK4; src/lib/interface.ts).
(function () {
  var choice = null;
  var last = null;
  try {
    choice = localStorage.getItem('infvr.appearance');
    last = localStorage.getItem('infvr.theme');
  } catch (e) {
    // kein Speicher: Meldung des Systems oder dunkel
  }
  var report = null;
  try {
    if (typeof window.matchMedia === 'function') {
      if (window.matchMedia('(prefers-color-scheme: dark)').matches) report = 'dark';
      else if (window.matchMedia('(prefers-color-scheme: light)').matches) report = 'light';
    }
  } catch (e) {
    report = null;
  }
  var theme;
  if (choice === 'light' || choice === 'dark') theme = choice;
  else if (choice === 'system') theme = report || 'dark';
  else if (last === 'light' || last === 'dark') theme = last;
  else theme = report || 'dark';
  document.documentElement.setAttribute('data-theme', theme);
  var ui = null;
  try {
    ui = localStorage.getItem('infvr.interface');
  } catch (e) {
    ui = null;
  }
  if (ui === 'new' || ui === 'classic') document.documentElement.setAttribute('data-ui', ui);
})();
