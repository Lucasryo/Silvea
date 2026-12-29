import { describe, expect, it } from 'vitest';
import { render } from 'svelte/server';
import type { Via } from '../nucleo/tipos';
import { novoItem, VIAS } from './conta';

Object.assign(globalThis, { addEventListener: () => {}, location: { pathname: '/', search: '' }, document: { addEventListener: () => {}, hidden: false } });

describe('por onde vai o remédio', () => {
  it('todas as vias aparecem, seja qual for a escolhida: trocar de "Outra via" tem volta', async () => {
    const { default: Item } = await import('./Item.svelte');
    const nada = (): void => {};
    for (const via of Object.keys(VIAS) as Via[]) {
      const i = { ...novoItem('a', { id: null, nome: 'Dexametasona creme' }), via };
      const t = render(Item, { props: { i, n: 0, total: 1, hora: null, aberto: true, avisos: [], primeira: true, onabre: nada, onmuda: nada, onanda: nada, ontira: nada, ontroca: nada } }).body;
      expect(t.match(/role="radio"/g), via).toHaveLength(5);
      expect(t, via).toMatch(new RegExp(`aria-checked="true"[^>]*>(<!--.*?-->)*${VIAS[via]}`));
      expect(t).toContain('Outra via');
    }
  });
});
