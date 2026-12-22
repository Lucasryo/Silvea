<script lang="ts">
  import { rota } from '../nucleo/rota.svelte';
  import Gota from '../pecas/Gota.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import type { Decisao } from './leitura';
  /** Uma decisão por vez, a de cima viva. "Depois" manda para o fim da pilha, sem esconder. */
  const { v, onabre }: { v: Decisao[]; onabre: (q: 'meta' | 'parados' | 'agenda', d: Decisao, de: Origem) => void } = $props();
  let depois = $state.raw<string[]>([]);
  const fila = $derived([...v.filter((d) => !depois.includes(d.id)), ...depois.flatMap((id) => v.filter((d) => d.id === id))]);
  const d = $derived(fila[0]);
  const vez = $derived(d ? v.findIndex((x) => x.id === d.id) + 1 : 0);
</script>

<section class={['pilha-viva', { funda: fila.length > 1 }]} aria-label="Pede você">
  {#if d}
    {#key d.id}
      <div class="topo">
        <div class="linha larga"><span class="apoio">Pede você, {vez} de {v.length}</span><span class="pontos" aria-hidden="true">{#each v as x (x.id)}<i class={{ vez: x.id === d.id }}></i>{/each}</span></div>
        <div aria-live="polite"><h2>{d.titulo}</h2><p class="apoio">{d.texto}</p></div>
        <div class="linha acoes">
          <button class="bt tinta" onclick={(e) => ('vai' in d.acao ? rota.vai(d.acao.vai) : onabre(d.acao.abre, d, origemDe(e)))}>{d.acao.nome}</button>
          {#if fila.length > 1}<button class="bt solto" onclick={() => (depois = [...depois.filter((x) => x !== d.id), d.id])}>Depois</button>{/if}
        </div>
      </div>
    {/key}
  {:else}
    <div class="topo calmo"><Gota t={34} /><div><h2>Nada pede você agora</h2><p class="apoio">Autorização parada, orçamento sem resposta e agenda vazia aparecem aqui.</p></div></div>
  {/if}
</section>

<style>
  .pilha-viva {
    position: relative;
    display: grid;
    margin-bottom: 12px;
  }
  .funda::before,
  .funda::after {
    content: '';
    position: absolute;
    inset: 40px 14px -7px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: #fff;
  }
  .funda::before {
    inset: 40px 28px -13px;
  }
  .topo {
    position: relative;
    z-index: 1;
    display: grid;
    align-content: space-between;
    gap: 14px;
    padding: 18px 20px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: #fff;
    box-shadow: 0 10px 28px rgb(20 32 27 / 0.08);
    animation: chega 380ms var(--curva);
  }
  @keyframes chega {
    from {
      opacity: 0;
      transform: translateY(10px) scale(0.97);
    }
  }
  h2 {
    font-size: 18px;
    line-height: 1.25;
    text-wrap: balance;
  }
  h2 + p {
    margin-top: 6px;
  }
  .pontos {
    display: flex;
    gap: 4px;
  }
  i {
    width: 18px;
    height: 5px;
    border-radius: 999px;
    background: var(--linha);
  }
  .vez {
    background: var(--ambar);
  }
  .acoes {
    justify-content: space-between;
  }
  .calmo {
    display: flex;
    align-items: center;
    justify-content: flex-start;
  }
</style>
