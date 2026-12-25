<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { duracao, horaDe } from '../nucleo/tempo';
  import type { Checagem, Instante, ItemInfusao } from '../nucleo/tipos';
  import Bolsa from './Bolsa.svelte';
  import { agoraNa, cheia, corDa, horarios, poltrona, valeDe } from './conta';

  /** As bolsas penduradas no tempo da poltrona: a largura é o tempo de cada uma. Tocar abre o item. */
  interface Props { itens: ItemInfusao[]; inicio: Instante | null; checagens?: Checagem[]; viva?: boolean; aberto?: string | null; onabre?: (id: string) => void }
  const { itens, inicio, checagens = [], viva = true, aberto = null, onabre }: Props = $props();
  const h = $derived(horarios(inicio, itens));
  const total = $derived(poltrona(itens));
  const agora = $derived(agoraNa({ inicio, itens, checagens }, sessao.agora));
  const fim = $derived(h.reduce((m, x) => Math.max(m, x?.ate ?? 0), 0));
  const parte = $derived(inicio && fim ? (sessao.agora - Date.parse(inicio)) / (fim - Date.parse(inicio)) : -1);
  const hora = (q: number): string => horaDe(q, sessao.fuso);
</script>

<div class="varal" role="group" aria-label="Tempo de poltrona: {duracao(total)}{inicio && fim ? `, das ${hora(Date.parse(inicio))} às ${hora(fim)}` : ''}">
  <div class="trilho">
    {#each itens as i, k (i.id)}
      {const c = $derived(valeDe(i.id, checagens))}
      {const corre = $derived(viva && agora.corre?.item.id === i.id)}
      {const nivel = $derived(corre ? agora.corre!.nivel : c?.tipo === 'feito' && i.via === 'ev' ? 0 : i.via === 'ev' ? cheia(i.volume_ml) : 0)}
      <button class={['vaga', { sos: i.se_necessario, on: aberto === i.id }]} style:flex="{Math.max(i.minutos ?? 0, 12)} 1 78px" style:--c={corDa(i.medicamento)} disabled={!onabre} onclick={() => onabre?.(i.id)} aria-label="{i.medicamento}{h[k] ? `, das ${hora(h[k].de)} às ${hora(h[k].ate)}` : i.se_necessario ? ', só se precisar' : ''}">
        <span class="fio"></span><Bolsa {nivel} cor={corDa(i.medicamento)} w={42} {corre} />
        <b class="corta">{i.medicamento}</b><small>{i.se_necessario ? 'se precisar' : h[k] ? hora(h[k].de) : i.minutos ? `${i.minutos} min` : 'sem tempo'}</small>
      </button>
    {/each}
    {#if viva && parte > 0 && parte < 1 && checagens.length}<i class="agora" style:left="{parte * 100}%"></i>{/if}
  </div>
</div>

<style>
  .varal {
    overflow-x: auto;
    scrollbar-width: thin;
    padding-bottom: 4px;
  }
  .trilho {
    position: relative;
    display: flex;
    gap: 6px;
    min-width: min-content;
  }
  .vaga {
    display: grid;
    justify-items: center;
    min-width: 78px;
    max-width: 100%;
    padding: 0 4px 8px;
    border-radius: 0 0 var(--r) var(--r);
    text-align: center;
    transition: background-color 220ms;
  }
  .vaga:not(:disabled):hover {
    background: var(--nevoa);
  }
  .on {
    background: var(--suave);
  }
  .fio {
    justify-self: stretch;
    height: 8px;
    margin: 0 -4px 4px;
    border-radius: 4px;
    background: var(--c);
  }
  .sos .fio {
    background: none;
    border: 1.5px dashed var(--tinta-3);
  }
  b {
    max-width: 100%;
    margin-top: 6px;
    font-size: 13px;
    font-weight: 600;
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
    font-variant-numeric: tabular-nums;
  }
  .agora {
    position: absolute;
    top: -3px;
    width: 14px;
    height: 14px;
    margin-left: -7px;
    border: 3px solid var(--papel);
    border-radius: 50%;
    background: var(--tinta);
  }
</style>
