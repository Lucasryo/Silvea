<script lang="ts">
  import { flip } from 'svelte/animate';
  import { prefersReducedMotion } from 'svelte/motion';
  import { fly } from 'svelte/transition';
  import { pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import { noTempo } from './regra';
  import type { Pendencia } from './tipos';

  /** O que falta acertar, na linha do tempo. O que passou está acima de hoje, e a distância entre os dias aparece no fio. */
  const { itens, comEmpresa = true, onabre, onmudou }: { itens: Pendencia[]; comEmpresa?: boolean; onabre: (p: Pendencia, de: Origem) => void; onmudou: (p: Pendencia) => void } = $props();
  const nos = $derived(noTempo(itens, sessao.hoje));
  let indo = $state<string[]>([]);
  const dura = $derived(prefersReducedMotion.current ? 0 : 320);
  async function acertou(p: Pendencia): Promise<void> {
    indo = [...indo, p.id];
    try {
      onmudou(await pede<Pendencia>('PATCH', `/empresas/pendencias/${p.id}`, { versao: p.versao, situacao: 'resolvida' }, { repete: true }));
      avisos.mostra(`Acertado em ${p.empresa.nome}`);
    } catch (e) {
      avisos.ruim(recado(e));
    }
    indo = indo.filter((x) => x !== p.id);
  }
</script>

<ol class="tempo">
  {#each nos as n, i (n.dia)}
    <li class={['no sobe', n.tom]} style:--i={i} style:--vao="{n.vao}px" animate:flip={{ duration: dura }}>
      <p class="quando"><b>{n.nome}</b>{#if n.diz}<small>{n.diz}</small>{/if}</p>
      <div class="coisas">
        {#if !n.itens.length}<p class="miudo">{itens.length ? 'Nada vence hoje' : 'Nada para acertar'}</p>{/if}
        {#each n.itens as p (p.id)}
          <article class={{ indo: indo.includes(p.id) }} out:fly={{ x: 40, duration: dura }} animate:flip={{ duration: dura }}>
            <button class="abre" onclick={(e) => onabre(p, origemDe(e))}><b>{p.texto}</b><small>{[comEmpresa ? p.empresa.nome : '', p.quem].filter(Boolean).join(', ')}</small></button>
            <button class="bt" disabled={indo.includes(p.id)} aria-label="Acertou: {p.texto}" onclick={() => acertou(p)}>Acertou</button>
          </article>
        {/each}
      </div>
    </li>
  {/each}
</ol>

<style>
  .no {
    position: relative;
    display: grid;
    grid-template-columns: 128px minmax(0, 1fr);
    gap: 0 30px;
    padding-bottom: var(--vao);
  }
  .no::before,
  .no::after {
    content: '';
    position: absolute;
    left: 142px;
  }
  /* O fio: do ponto deste dia até o do próximo. */
  .no::before {
    top: 20px;
    bottom: -10px;
    width: 2px;
    background: var(--linha-forte);
  }
  .no:last-child::before {
    display: none;
  }
  .passou::before {
    background: repeating-linear-gradient(var(--critico) 0 4px, transparent 4px 8px);
    opacity: 0.55;
  }
  .no::after {
    top: 13px;
    width: 10px;
    height: 10px;
    margin-left: -4px;
    border: 2px solid var(--tinta-3);
    border-radius: 50%;
    background: var(--papel);
  }
  .passou::after {
    border-color: var(--critico);
  }
  .hoje::after {
    top: 11px;
    width: 14px;
    height: 14px;
    margin-left: -6px;
    border-color: var(--cor-funda);
    background: var(--cor);
  }
  .quando {
    padding-top: 8px;
    text-align: right;
  }
  .quando b {
    display: block;
    font-weight: 600;
  }
  .quando b::first-letter {
    text-transform: uppercase;
  }
  .quando small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
    white-space: nowrap;
  }
  .passou .quando small {
    color: var(--critico);
    font-weight: 550;
  }
  .coisas .miudo {
    padding-top: 9px;
  }
  article {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-right: 6px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: var(--papel);
    transition: border-color 160ms, box-shadow 200ms, opacity 200ms;
  }
  article:hover {
    border-color: var(--linha-forte);
    box-shadow: var(--sombra);
  }
  article + article {
    margin-top: 6px;
  }
  .indo {
    opacity: 0.5;
  }
  .abre {
    flex: 1;
    min-width: 0;
    min-height: 48px;
    padding: 8px 12px;
    border-radius: var(--r);
  }
  .abre b {
    display: block;
    font-weight: 550;
  }
  .abre small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  article .bt {
    flex: none;
  }
  @media (max-width: 760px) {
    .no {
      grid-template-columns: minmax(0, 1fr);
      padding-left: 24px;
    }
    .no::before,
    .no::after {
      left: 6px;
    }
    .quando {
      display: flex;
      align-items: baseline;
      gap: 8px;
      padding: 6px 0;
      text-align: left;
    }
    .coisas .miudo {
      padding: 0 0 4px;
    }
  }
</style>
