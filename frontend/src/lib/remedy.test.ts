import { describe, expect, it } from 'vitest';
import { segments } from './remedy';

describe('Abhilfe der Systemprüfung', () => {
  it('START-008/AK9: Adressen werden Links, Befehle in Backticks Code, der Rest Text', () => {
    expect(segments('Docker Engine verwenden (etwa `docker context use default`); siehe https://docs.docker.com/engine/install/.')).toEqual([
      { kind: 'text', text: 'Docker Engine verwenden (etwa ' },
      { kind: 'code', text: 'docker context use default' },
      { kind: 'text', text: '); siehe ' },
      { kind: 'link', text: 'https://docs.docker.com/engine/install/' },
      { kind: 'text', text: '.' },
    ]);
    expect(segments('nur Text')).toEqual([{ kind: 'text', text: 'nur Text' }]);
    // kein HTML: spitze Klammern bleiben Text
    expect(segments('<b>x</b>')).toEqual([{ kind: 'text', text: '<b>x</b>' }]);
  });
});
