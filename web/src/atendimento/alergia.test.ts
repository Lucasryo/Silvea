import { describe, expect, it } from 'vitest';

const telas = import.meta.glob<string>('../**/*.svelte', { query: '?raw', import: 'default', eager: true });

describe('alergia', () => {
  it('nunca aparece cortada: a etiqueta que mostra a lista quebra a linha', () => {
    // `.etiqueta` não quebra a linha. Com quatro alergias, as duas últimas sumiam e a lista parecia completa.
    const mostram = Object.entries(telas).filter(([, t]) => /class=\{?\[?'?"?etiqueta[^>]*>(?:(?!<\/button>|<\/span>).)*Alergia a /s.test(t));
    expect(mostram.map(([f]) => f.split('/').pop()).sort()).toEqual(expect.arrayContaining(['DaPessoa.svelte', 'Ficha.svelte']));
    for (const [f, t] of mostram) expect(/\.etiqueta \{[^}]*white-space: normal/.test(t), f).toBe(true);
  });
});
