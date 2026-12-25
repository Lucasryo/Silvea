<script lang="ts">
  import { VE } from '../areas/dados';
  import { SISTEMAS, type Jeito, type ParteId } from '../areas/sistemas';
  import type { AreaId } from '../areas/tipos';
  import { lista } from '../nucleo/texto';
  import ParteEmMiniatura from './ParteEmMiniatura.svelte';
  import { menuDe, partesDe } from './tipos';

  /** O sistema que a clínica vai abrir, em pequeno: o menu dela e a consulta por dentro. Dá para trocar de pessoa e de parte. */
  interface Props { areas: AreaId[]; jeito: Jeito; clinica: string; fora?: string[]; usa?: string[] }
  const { areas, jeito, clinica, fora = [], usa = [] }: Props = $props();
  type Olho = AreaId | 'balcao';
  let quem = $state<Olho | null>(null);
  let toque = $state<ParteId | null>(null);
  const PESSOAS = $derived<{ v: Olho; t: string }[]>([...areas.map((a) => ({ v: a, t: areas.length > 1 ? SISTEMAS[a].nome : 'Quem atende' })), ...(jeito === 'equipe' ? [{ v: 'balcao' as const, t: 'Recepção' }] : [])]);
  const olho = $derived(PESSOAS.find((p) => p.v === quem)?.v ?? areas[0]!);
  const balcao = $derived(olho === 'balcao');
  const area = $derived(olho === 'balcao' ? areas[0]! : olho);
  const menu = $derived(menuDe(balcao ? areas : [area], balcao, jeito, usa));
  const s = $derived(SISTEMAS[area]);
  const partes = $derived(partesDe(area, fora, usa));
  const parte = $derived(partes.find((p) => p.id === toque) ?? partes[1] ?? partes[0]!);
  const DIA = $derived(['8:00', '9:00', '10:15', '14:00', '15:30'].map((h, i) => ({ h, a: areas[i % areas.length]!, ocupa: i !== 3 })).map((d, i) => ({ ...d, nome: i < areas.length ? VE[d.a].nome : (d.a === 'veterinaria' ? ['Thor', 'Pipoca', 'Louro', 'Bolota', 'Nino'] : ['Bruno Lacerda', 'Selma Duarte', 'Breno Siqueira', 'Artur Lins', 'Nair Coelho'])[i]! })));
</script>

<section aria-label="Como a clínica vai ver">
  {#if PESSOAS.length > 1}<div class="olhos" role="group" aria-label="Ver como">{#each PESSOAS as p (p.v)}<button type="button" aria-pressed={p.v === olho} onclick={() => { quem = p.v; toque = null; }}>{p.t}</button>{/each}</div>{/if}
  <p class="so-leitor">No menu: {lista(menu.map((m) => m.nome))}.{#if !balcao} Na {s.ato}: {lista(partes.map((p) => p.nome))}.{/if}</p>
  <div class="janela">
    <div class="menu" aria-hidden="true">
      <b class="corta">{clinica || 'A clínica'}</b>
      <ul>
        <li>Hoje</li>
        {#each menu as m (m.raiz)}<li class={{ aqui: m.raiz === (balcao ? 'agenda' : 'atendimento') }}>{m.nome}</li>{/each}
        <li class="resto">Dinheiro</li><li class="resto">Gestão</li>
      </ul>
    </div>
    {#key olho}<div class="folha surge">
      {#if balcao}
        <header><b>Agenda</b><small>segunda, 21</small></header>
        <ul class="dia" aria-hidden="true">{#each DIA as d (d.h)}<li><small>{d.h}</small>{#if d.ocupa}<span style:--pasta="var(--pasta-{(areas.indexOf(d.a) % 8) + 1})"><b class="corta">{d.nome}</b><small class="corta">{SISTEMAS[d.a].ato === 'sessão' ? 'Sessão' : 'Consulta'}{areas.length > 1 ? `, ${SISTEMAS[d.a].nome.toLowerCase()}` : ''}</small></span>{:else}<span class="vago">livre</span>{/if}</li>{/each}</ul>
      {:else}
        <header><b class="corta">{VE[area].nome}</b><small class="corta">{VE[area].sub}</small></header>
        <div class="partes" role="group" aria-label="O que a {s.ato} tem dentro">{#each partes as p (p.id)}<button type="button" aria-pressed={p.id === parte.id} onclick={() => (toque = p.id)}>{p.nome}</button>{/each}</div>
        <div class="dentro">{#key parte.id}<ParteEmMiniatura parte={parte.id} {area} corpo={s.corpo ?? false} />{/key}</div>
      {/if}
    </div>{/key}
  </div>
</section>

<style>
  section {
    display: grid;
    gap: 10px;
    min-width: 0;
  }
  .olhos {
    display: flex;
    flex-wrap: wrap;
    gap: 2px;
    justify-self: start;
    padding: 3px;
    border-radius: var(--r);
    background: var(--bandeja);
  }
  .olhos button {
    min-height: 28px;
    padding: 3px 11px;
    border-radius: 6px;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 500;
    transition: background-color 180ms;
  }
  .olhos [aria-pressed='true'] {
    background: #fff;
    box-shadow: var(--sombra-p);
    color: var(--tinta);
  }
  .janela {
    display: grid;
    grid-template-columns: 148px minmax(0, 1fr);
    height: 366px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: #fff;
    box-shadow: var(--sombra-p);
    overflow: hidden;
  }
  .menu {
    min-width: 0;
    padding: 14px 0 0;
    border-right: 1px solid var(--linha);
    font-size: 12.5px;
  }
  .menu > b {
    display: block;
    margin: 0 14px 8px;
  }
  .menu li {
    position: relative;
    padding: 3px 14px;
    color: var(--tinta-2);
    line-height: 1.55;
    animation: chega 900ms var(--curva);
  }
  /* A tela que entra chega acesa e apaga: dá para ver o que mudou de um tipo para o outro. */
  @keyframes chega {
    from {
      background: var(--suave);
      transform: translateX(-10px);
      opacity: 0;
    }
    35% {
      background: var(--suave);
      transform: none;
      opacity: 1;
    }
  }
  .menu .aqui {
    color: var(--tinta);
    font-weight: 600;
  }
  .aqui::before {
    content: '';
    position: absolute;
    inset: 5px auto 5px 0;
    width: 3px;
    border-radius: 0 3px 3px 0;
    background: var(--cor);
  }
  .menu .resto {
    color: var(--tinta-3);
  }
  .menu li:not(.resto) + .resto {
    margin-top: 6px;
  }
  .folha {
    display: grid;
    grid-template-rows: auto auto minmax(0, 1fr);
    min-width: 0;
  }
  header {
    display: grid;
    padding: 12px 16px 10px;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .partes {
    display: flex;
    gap: 16px;
    padding: 0 16px;
    border-bottom: 1px solid var(--linha);
    overflow-x: auto;
    scrollbar-width: none;
  }
  .partes button {
    position: relative;
    flex: none;
    min-height: 34px;
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 550;
    outline-offset: -2px;
  }
  .partes button:hover,
  .partes [aria-pressed='true'] {
    color: var(--tinta);
  }
  .partes button::after {
    content: '';
    position: absolute;
    inset: auto 0 0;
    height: 2.5px;
    border-radius: 2px 2px 0 0;
    background: var(--cor);
    transform: scaleX(0);
    transition: transform 280ms var(--curva);
  }
  .partes [aria-pressed='true']::after {
    transform: none;
  }
  .dentro {
    padding: 18px 16px;
  }
  .dia {
    grid-row: 2 / 4;
    padding: 2px 16px;
    border-top: 1px solid var(--linha);
  }
  .dia li {
    display: grid;
    grid-template-columns: 46px minmax(0, 1fr);
    align-items: center;
    min-height: 56px;
    font-size: 13px;
  }
  .dia span {
    display: grid;
    padding: 6px 11px;
    border: 1px solid var(--linha);
    border-radius: var(--r-p);
    box-shadow: inset 3px 0 0 var(--pasta);
  }
  .dia .vago {
    border-style: dashed;
    box-shadow: none;
    color: var(--tinta-2);
  }
  @media (pointer: coarse) {
    .olhos button,
    .partes button {
      min-height: 44px;
    }
  }
  @container tipo (max-width: 460px) {
    .janela {
      grid-template-columns: 116px minmax(0, 1fr);
    }
    .menu li {
      padding-inline: 10px 4px;
    }
    .menu > b {
      margin-inline: 10px 4px;
    }
    .dentro,
    header,
    .partes,
    .dia {
      padding-inline: 12px;
    }
  }
</style>
