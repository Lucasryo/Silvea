<script lang="ts">
  import type { Exame } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { ESTADOS, fraseDoOrgao, orgaoDe } from './dados';

  type X = Exame[string];
  interface Props { k: string; atual: X | undefined; de: Origem; leitura: boolean; onfecha: () => void; onmuda: (k: string, x: X | null) => void }
  const { k, atual, de, leitura, onfecha, onmuda }: Props = $props();
  const o = $derived(orgaoDe(k)!);
  const poe = (e: X['e']): void => onmuda(k, atual?.e === e ? null : { e, t: e === 'ok' ? [] : (atual?.t ?? []) });
  function achado(t: string): void {
    const tem = atual?.t ?? [];
    onmuda(k, { e: atual?.e === 'alt' ? 'alt' : 'olho', t: tem.includes(t) ? tem.filter((x) => x !== t) : [...tem, t] });
  }
</script>

<Pop titulo={o.nome} sub="Como está no exame de hoje?" {de} largura={340} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <div class="estados">
        {#each Object.entries(ESTADOS) as [e, x], i (e)}
          <button class={['est', x.tom, { sim: atual?.e === e }]} aria-pressed={atual?.e === e} disabled={leitura} data-foco={i === 0 || undefined} onclick={() => poe(e as X['e'])}><Icone nome={x.icone} />{x.nome}</button>
        {/each}
      </div>
      {#if atual && atual.e !== 'ok'}
        <div class="fichas sobe">{#each o.achados as t (t)}<button class={{ sim: atual.t.includes(t) }} aria-pressed={atual.t.includes(t)} disabled={leitura} onclick={() => achado(t)}>{t}</button>{/each}</div>
      {/if}
      {#if atual}<p class="frase sobe">{fraseDoOrgao(k, atual)}</p>{/if}
      <button class="bt tinta todo" onclick={fecha}>Pronto</button>
    </div>
  {/snippet}
</Pop>

<style>
  .estados {
    display: grid;
    gap: 8px;
  }
  .est {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: var(--alvo-g);
    padding: 0 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    font-weight: 600;
  }
  .sim.feito {
    border-color: var(--feito);
    background: var(--feito-suave);
    color: var(--feito);
  }
  .sim.atencao {
    border-color: var(--atencao);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .sim.critico {
    border-color: var(--critico);
    background: var(--critico-suave);
    color: var(--critico);
  }
  .fichas {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .fichas button {
    min-height: var(--alvo);
    padding: 0 14px;
    border: 1px solid var(--linha-forte);
    border-radius: 999px;
    font-size: 13px;
    font-weight: 500;
  }
  .fichas .sim {
    border-color: var(--cor);
    background: var(--suave);
    color: var(--link);
  }
  .frase {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
    font-size: 13.5px;
  }
</style>
