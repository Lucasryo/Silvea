<script lang="ts">
  import { mesDe } from '../dinheiro/mes';
  import { reais } from '../nucleo/dinheiro';
  import { liga } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import { mostra } from './leitura';
  import { fitas, porHora } from './margem';
  import type { Periodo, Tabela } from './tipos';

  /** De cada atendimento, para onde vai o preço. A fita tem o tamanho do preço, e a parte âmbar é o que fica. */
  const { t, p }: { t: Tabela; p: Periodo } = $props();
  const CABE = 8;
  const todas = $derived(fitas(t, reais));
  const v = $derived(todas.slice(0, CABE));
  const teto = $derived(Math.max(1, ...v.map((f) => f.tamanho)));
  const abertas = $derived(todas.filter((f) => f.sobra === null).length);
  const hora = $derived(porHora(t, reais));
  const tem = (k: string): boolean => v.some((f) => f.pedacos.some((x) => x.v === k));
  const LEGENDA = [{ v: 'sobra', t: 'Sobra' }, { v: 'repasse', t: 'Repasse' }, { v: 'material', t: 'Material' }, { v: 'taxa', t: 'Taxa' }, { v: 'aberto', t: 'A dividir no repasse' }];
</script>

<section class="bandeja sem-papel" aria-label="De cada atendimento, o que fica">
  <header><h3 class="cresce">De cada atendimento, o que fica</h3><ul class="legenda" aria-hidden="true">{#each LEGENDA.filter((x) => tem(x.v)) as x (x.v)}<li><i class={x.v}></i>{x.t}</li>{/each}</ul></header>
  <div class="miolo">
    {#if hora}<p class="hora">{hora}</p>{/if}
    <ul>
      {#each v as f, i (f.nome)}
        <li>
          <span class="nome"><b>{f.nome}</b><small>{plural(f.quantos, 'vez', 'vezes')}</small></span>
          <span class="meio"><span class="fita" aria-hidden="true" style:width="{(f.tamanho / teto) * 100}%" style:--i={i}>{#each f.pedacos as x (x.v)}<i class={x.v} style:flex-grow={x.valor} title="{x.t} {reais(x.valor)}"></i>{/each}</span><small>{f.diz}</small></span>
          <span class="fica">{#if f.sobra === null}<strong class="nada">{reais(f.resto)}</strong><small>antes do repasse</small>{:else}<strong class={{ falta: f.sobra < 0 }}>{reais(f.sobra)}</strong><small>{f.sobra < 0 ? 'cada um dá prejuízo' : f.margem === null ? 'fica' : `fica, ${mostra('porcento', f.margem)}`}</small>{/if}</span>
        </li>
      {/each}
    </ul>
    {#if todas.length > CABE || abertas}<p class="miudo">{#if todas.length > CABE}Os {CABE} que mais trouxeram dinheiro. Os outros estão na tabela.{' '}{/if}{#if abertas}{plural(abertas, 'procedimento espera', 'procedimentos esperam')} o repasse fechar para mostrar a sobra.{#if sessao.tem('repasses')}{' '}<a href="/repasses?mes={mesDe(p.ate)}" {@attach liga}>Ver os repasses</a>{/if}{/if}</p>{/if}
  </div>
</section>

<style>
  .bandeja {
    margin-bottom: 14px;
  }
  h3 {
    font-size: 13px;
  }
  .legenda {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 14px;
    font-size: 12.5px;
  }
  .legenda li {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .legenda i {
    width: 10px;
    height: 10px;
    border-radius: 3px;
  }
  .miolo {
    padding: 4px 14px 10px;
  }
  .hora {
    padding: 10px 0;
    border-bottom: 1px solid var(--linha);
    font-size: 15px;
    font-weight: 600;
  }
  .miolo li {
    display: grid;
    grid-template-columns: 150px minmax(0, 1fr) 118px;
    align-items: center;
    gap: 16px;
    padding: 9px 0;
  }
  .miolo li + li {
    border-top: 1px solid var(--linha);
  }
  b,
  strong {
    font-weight: 600;
  }
  .nome,
  .fica,
  .meio {
    display: grid;
    min-width: 0;
  }
  .meio {
    gap: 5px;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .fica {
    justify-items: end;
    text-align: right;
  }
  strong {
    font-size: 15px;
  }
  .nada {
    color: var(--tinta-3);
    font-weight: 500;
  }
  .falta {
    color: var(--critico);
  }
  .fita {
    display: flex;
    gap: 2px;
    height: 16px;
    transform-origin: left;
    animation: estica 420ms var(--curva) calc(var(--i) * 40ms) backwards;
  }
  .fita i {
    flex: 1 1 0;
    min-width: 2px;
  }
  .fita i:first-child {
    border-radius: 5px 0 0 5px;
  }
  .fita i:last-child {
    border-radius: 0 5px 5px 0;
  }
  .fita i:only-child {
    border-radius: 5px;
  }
  .sobra {
    background: var(--cor);
  }
  .repasse {
    background: color-mix(in srgb, var(--cor) 42%, var(--papel));
  }
  .material {
    background: var(--tinta-2);
  }
  .taxa {
    background: color-mix(in srgb, var(--tinta-3) 48%, var(--papel));
  }
  .aberto {
    background: repeating-linear-gradient(-45deg, var(--linha-forte) 0 3px, var(--nevoa) 3px 7px);
  }
  @keyframes estica {
    from {
      transform: scaleX(0);
    }
  }
  .miudo {
    padding-top: 8px;
    border-top: 1px solid var(--linha);
  }
  .miudo a {
    color: var(--link);
    font-weight: 550;
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  @media (max-width: 640px) {
    .bandeja header {
      flex-wrap: wrap;
      padding-block: 8px;
    }
    h3 {
      flex-basis: 100%;
    }
    .miolo li {
      grid-template-columns: minmax(0, 1fr) auto;
      gap: 6px 12px;
    }
    .meio {
      grid-row: 2;
      grid-column: 1 / -1;
    }
  }
</style>
