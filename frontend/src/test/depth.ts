// Prüfhelfer für die Gestaltung (UI-002/AK3, AK5, UI-003/AK3): Stile für Tiefe stehen nur
// an Bedienelementen, gewählte Einträge tragen ihr Attribut, schwebend sind nur Leiste,
// Dialoge und Menüs.
import { expect } from 'vitest';

const OPERABLE = 'button, a[href], input, select, textarea, [role="switch"], [role="tab"], [role="option"], [role="menuitem"]';
const FLOATING = 'nav, dialog, [role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"]';

function describe(el: Element): string {
  const text = (el.textContent ?? '').trim().replace(/\s+/g, ' ').slice(0, 40);
  return `<${el.tagName.toLowerCase()} class="${el.getAttribute('class') ?? ''}">${text}`;
}

/** Befunde in einem gezeichneten Teil der Oberfläche; leer, wenn alles stimmt. */
export function depthProblems(root: ParentNode = document.body): string[] {
  const out: string[] = [];
  // Klassen der gemeinsamen Stile, die Tiefe oder die Gestalt eines Bedienelements geben
  for (const el of root.querySelectorAll('.primary, .danger, .button, .link')) {
    if (!el.matches(OPERABLE)) out.push(`Stil eines Bedienelements an ${describe(el)}`);
  }
  // gewählt: nur an bedienbaren Einträgen (UI-002/AK5)
  for (const el of root.querySelectorAll('[aria-pressed], [aria-current="page"], [aria-current="true"], [aria-selected]')) {
    if (!el.matches(OPERABLE)) out.push(`Auswahlzustand an ${describe(el)}`);
  }
  // Auswahl nur über das Attribut, nicht über eine Klasse
  for (const el of root.querySelectorAll('.active, .selected')) out.push(`Auswahl über eine Klasse an ${describe(el)}`);
  // schwebend: nur Leiste der Reiter, Dialoge und Menüs (UI-003/AK3)
  for (const el of root.querySelectorAll('.float')) {
    if (!el.matches(FLOATING)) out.push(`schwebende Fläche an ${describe(el)}`);
  }
  return out;
}

export function expectDepthOnlyOnControls(root: ParentNode = document.body) {
  expect(depthProblems(root)).toEqual([]);
}
