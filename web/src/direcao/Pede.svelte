<script lang="ts">
  import { slide } from 'svelte/transition';
  import { cubicOut } from 'svelte/easing';
  import { prefersReducedMotion } from 'svelte/motion';
  import { rota } from '../nucleo/rota.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import type { Decisao } from './leitura';
  /** O que espera uma decisão, do mais urgente ao que pode esperar. Uma aberta por vez: a de cima já vem assim. */
  const { v, onabre }: { v: Decisao[]; onabre: (q: 'meta' | 'parados' | 'agenda', d: Decisao, de: Origem) => void } = $props();
  let escolhida = $state<string | null>(null);
  const aberta = $derived(v.find((d) => d.id === escolhida)?.id ?? v[0]?.id);
  const move = $derived({ duration: prefersReducedMotion.current ? 0 : 240, easing: cubicOut });
</script>

<section class="bandeja" aria-labelledby="t-pede">
  <header><h2 id="t-pede">Pede decisão</h2>{#if v.length}<b class="quantas">{v.length}</b>{/if}</header>
  <div class="miolo">
    {#if v.length}
      <ul>
        {#each v as d (d.id)}
          <li class={{ aberta: d.id === aberta }}>
            <button class="cima" aria-expanded={d.id === aberta} onclick={() => (escolhida = d.id)}><span class="cresce">{d.titulo}</span>{#if d.id !== aberta}<Icone nome="baixo" t={15} />{/if}</button>
            {#if d.id === aberta}
              <div class="dentro" transition:slide={move}><p>{d.texto}</p><button class="bt" onclick={(e) => ('vai' in d.acao ? rota.vai(d.acao.vai) : onabre(d.acao.abre, d, origemDe(e)))}>{d.acao.nome}</button></div>
            {/if}
          </li>
        {/each}
      </ul>
    {:else}<p class="apoio calmo">Nada espera você agora. Autorização parada, orçamento sem resposta e agenda vazia aparecem aqui.</p>{/if}
  </div>
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
  }
  header h2 {
    color: var(--tinta);
    font-size: 14px;
  }
  .quantas {
    min-width: 20px;
    padding: 0 6px;
    border-radius: 6px;
    background: var(--ambar);
    color: var(--sobre-ambar, var(--tinta));
    font-size: 12px;
    font-weight: 650;
    line-height: 20px;
    text-align: center;
  }
  .miolo {
    flex: 1;
    padding: 5px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  .cima {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 44px;
    padding: 8px 11px;
    border-radius: 7px;
    font-weight: 500;
    text-align: left;
  }
  .cima:hover {
    background: var(--nevoa);
  }
  .cima :global(svg) {
    color: var(--tinta-3);
  }
  .aberta .cima {
    font-weight: 600;
  }
  .dentro {
    padding: 0 11px 13px;
  }
  .dentro p {
    margin: -4px 0 10px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .calmo {
    padding: 14px 11px;
  }
</style>
