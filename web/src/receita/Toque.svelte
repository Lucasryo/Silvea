<script lang="ts">
  import { plural } from '../nucleo/texto';
  import type { ItemReceita } from '../nucleo/tipos';
  import type { Campos } from './estado.svelte';
  import { doseFalada, UNIDADES, unidades } from './palavras';

  /** Quanto, quando e até quando, num toque. Quem escreve a frase com isto é o servidor. */
  interface Props { x: Pick<ItemReceita, 'dose' | 'vezes' | 'se_precisar' | 'dias' | 'continuo' | 'unidade'>; id: string; ontoca: (p: Campos) => void }
  const { x, id, ontoca }: Props = $props();
  const VEZES = [{ v: 1, t: '1 vez por dia' }, { v: 2, t: 'de 12 em 12 h' }, { v: 3, t: 'de 8 em 8 h' }, { v: 4, t: 'de 6 em 6 h' }];
  const DIAS = [3, 5, 7, 10];
  /** Meio comprimido existe; meia gota, não. Pomada se passa, e ninguém conta. */
  const doses = $derived(/^(?:comprimido|cápsula|unidade)$/.test(x.unidade) ? [0.5, 1, 2] : [1, 2]);
  const numero = (t: string, max: number): number | null => { const n = Number(t.trim().replace(',', '.')); return n > 0 && n <= max ? n : null; };
  const outro = (v: number | null, l: number[]): string => (v && !l.includes(v) ? String(v).replace('.', ',') : '');
</script>

<div class="toque">
  {#if !x.unidade}
    <div class="parte" role="group" aria-label="Em que unidade"><small>Em que unidade</small><div class="linha quebra">{#each UNIDADES as u, n (u)}<button id={n ? undefined : id} type="button" class="pilula" onclick={() => ontoca({ unidade: u })}>{u}</button>{/each}</div></div>
  {:else if x.unidade !== 'aplicação'}
    <div class="parte" role="group" aria-label="Quanto"><small>Quanto</small><div class="linha quebra">
      {#each doses as d, n (d)}<button id={n ? undefined : id} type="button" class="pilula" aria-pressed={x.dose === d} onclick={() => ontoca({ dose: x.dose === d ? null : d })}>{doseFalada(d, x.unidade)}</button>{/each}
      <label class="outro"><input class="entrada" inputmode="decimal" autocomplete="off" maxlength="6" aria-label="Outro tanto, em {unidades(x.unidade, 2)}" placeholder="Outro" value={outro(x.dose, doses)} onchange={(e) => ontoca({ dose: numero(e.currentTarget.value, 1000) })} />{unidades(x.unidade, 2)}</label>
    </div></div>
  {/if}
  <div class="parte" role="group" aria-label="Quando"><small>Quando</small><div class="linha quebra">
    {#each VEZES as v (v.v)}<button type="button" class="pilula" aria-pressed={x.vezes === v.v} onclick={() => ontoca({ vezes: x.vezes === v.v ? null : v.v })}>{v.t}</button>{/each}
    <button type="button" class="pilula" aria-pressed={x.se_precisar} onclick={() => ontoca({ se_precisar: !x.se_precisar })}>se precisar</button>
  </div></div>
  <div class="parte" role="group" aria-label="Até quando"><small>Até quando</small><div class="linha quebra">
    {#each DIAS as d (d)}<button type="button" class="pilula" aria-pressed={x.dias === d} onclick={() => ontoca({ dias: x.dias === d ? null : d, continuo: false })}>{plural(d, 'dia', 'dias')}</button>{/each}
    <button type="button" class="pilula" aria-pressed={x.continuo} onclick={() => ontoca({ continuo: !x.continuo, dias: null })}>uso contínuo</button>
    <label class="outro"><input class="entrada" inputmode="numeric" autocomplete="off" maxlength="3" aria-label="Outro prazo, em dias" placeholder="Outro" value={outro(x.dias, DIAS)} onchange={(e) => { const d = numero(e.currentTarget.value, 365); ontoca({ dias: d && Math.round(d), continuo: false }); }} />dias</label>
  </div></div>
</div>

<style>
  .toque {
    display: grid;
    gap: 12px;
  }
  .parte {
    display: grid;
    gap: 6px;
  }
  small,
  .outro {
    font-size: 13px;
    color: var(--tinta-2);
  }
  .outro {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .outro input {
    width: 72px;
    min-height: var(--alvo);
  }
</style>
