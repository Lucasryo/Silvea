<script lang="ts">
  import { onMount } from 'svelte';
  import { flip } from 'svelte/animate';
  import Frase from '../config/Frase.svelte';
  import { AREAS } from '../config/frase';
  import Topo from '../config/Topo.svelte';
  import type { Regra, Regras } from '../gestao/tipos';
  import Chave from '../modulos/Chave.svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';

  /** As regras em ordem: quando duas mandam o contrário, vence a de cima. */
  let v = $state.raw<Regras | null>(null);
  let erro = $state('');
  let aberta = $state<Id | 'nova' | null>(null);
  let area = $state('');
  let indo = $state<string[]>([]);
  let leva = $state<Id | null>(null);
  let fixa = $state.raw<{ r: Regras['fixas'][number]; de: Origem } | null>(null);
  let painel = $state<HTMLElement>();
  async function busca(): Promise<void> {
    try {
      v = await le<Regras>('/regras');
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(async () => {
    await busca();
    if (innerWidth > 1100) aberta = v?.itens[0]?.id ?? null;
  });
  const areaDe = (r: Regra): string => v!.pecas.quando.find((q) => q.id === r.quando)?.area ?? '';
  const vista = $derived((v?.itens ?? []).filter((r) => !area || areaDe(r) === area));
  const n = (id: Id): number => v!.itens.findIndex((r) => r.id === id) + 1;
  const tem = $derived(new Set((v?.itens ?? []).map(areaDe)));
  function abre(id: Id | 'nova'): void {
    aberta = id;
    if (innerWidth <= 1100) requestAnimationFrame(() => painel?.scrollIntoView({ block: 'start', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' }));
  }
  async function vira(r: Regra, volta = false): Promise<void> {
    indo = [...indo, r.id];
    try {
      const novo = await pede<Regra>('PATCH', `/regras/${r.id}`, { versao: r.versao, ligada: !r.ligada });
      await busca();
      if (!volta) avisos.mostra(novo.ligada ? 'Regra ligada.' : 'Regra desligada.', () => void vira(novo, true));
    } catch (e) {
      if (ehErro(e, 'versao_antiga')) await busca();
      avisos.ruim(recado(e));
    }
    indo = indo.filter((x) => x !== r.id);
  }
  async function ordena(ids: Id[], conta = true): Promise<void> {
    const antes = v!.itens.map((r) => r.id);
    v = { ...v!, itens: ids.map((i) => v!.itens.find((r) => r.id === i)!) };
    try {
      await pede('PUT', '/regras/ordem', { ids });
      if (conta) avisos.mostra('Ordem guardada.', () => void ordena(antes, false));
    } catch (e) {
      avisos.ruim(recado(e));
    }
    await busca();
  }
  function move(id: Id, para: number, conta = true): void {
    const ids = v!.itens.map((r) => r.id).filter((x) => x !== id);
    ids.splice(para, 0, id);
    void ordena(ids, conta);
  }
  /** Separa o que acontece do que o sistema faz, para o olho achar a ação. */
  const parte = (r: { frase: string }): [string, string] => {
    const i = r.frase.indexOf(', ');
    return [r.frase.slice(0, i + 2), r.frase.slice(i + 2)];
  };
  const atual = $derived(v?.itens.find((r) => r.id === aberta) ?? null);
</script>

<div class="pagina">
  <Topo titulo="Regras da clínica" sub="Frases que o sistema segue. Toque numa delas para mudar ou testar."><button class="bt tinta" disabled={!v} onclick={() => abre('nova')}><Icone nome="mais" t={18} />Regra nova</button></Topo>
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
  {#if v}
    <div class="duas">
      <div>
        <div class="linha quebra" role="group" aria-label="Assunto"><button class="pilula" aria-pressed={!area} onclick={() => (area = '')}>Todas</button>{#each AREAS.filter((a) => tem.has(a.v)) as a (a.v)}<button class="pilula" aria-pressed={area === a.v} onclick={() => (area = area === a.v ? '' : a.v)}>{a.t}</button>{/each}</div>
        <div class="linha larga tit"><h2>Escritas pela clínica</h2><small>a de cima vence</small></div>
        <ol>
          {#each vista as r, i (r.id)}
            {const p = $derived(parte(r))}
            <li class={['sobe', { vez: aberta === r.id, off: !r.ligada, leva: leva === r.id }]} style:--i={Math.min(i, 8)} animate:flip={{ duration: 300 }}
              ondragover={(e) => { if (leva) e.preventDefault(); }} ondrop={(e) => { e.preventDefault(); if (leva && leva !== r.id) move(leva, n(r.id) - 1); leva = null; }}>
              <button class="punho" draggable="true" aria-label="Regra {n(r.id)}. Arraste ou use as setas para mudar a ordem" ondragstart={(e) => { leva = r.id; e.dataTransfer?.setData('text/plain', r.id); }} ondragend={() => (leva = null)}
                onkeydown={(e) => { const d = e.key === 'ArrowUp' ? -1 : e.key === 'ArrowDown' ? 1 : 0; const para = n(r.id) - 1 + d; if (d && para >= 0 && para < v!.itens.length) { e.preventDefault(); move(r.id, para); } }}>{n(r.id)}</button>
              <button class="abre" aria-pressed={aberta === r.id} onclick={() => abre(r.id)}>{p[0]}<b>{p[1]}</b>{#if !r.cumpre}<small>escrita, ainda sem efeito</small>{/if}</button>
              <Chave nome={r.frase} on={r.ligada} espera={indo.includes(r.id)} onmuda={() => vira(r)} />
              {#if r.vencida_por && r.ligada}<p class="briga"><Icone nome="alerta" t={17} /><span class="cresce">A {n(r.vencida_por)} manda o contrário e vem antes, então vence.</span><button class="bt link" onclick={() => move(r.id, n(r.vencida_por!) - 1)}>Pôr esta antes</button></p>{/if}
            </li>
          {:else}<li class="apoio nada">Nenhuma regra ainda. A primeira pode ser avisar quem atende quando a espera passa de 20 minutos.</li>{/each}
        </ol>
        {#if !area}
          <div class="linha larga tit"><h2>Protegem o paciente</h2><small>sempre ligadas</small></div>
          <ul>{#each v.fixas as f (f.id)}{const p = $derived(parte(f))}<li><button class="abre fixa" onclick={(e) => (fixa = { r: f, de: origemDe(e) })}><Icone nome="cadeado" t={17} /><span>{p[0]}<b>{p[1]}</b></span></button></li>{/each}</ul>
        {/if}
      </div>
      <div class="lado" bind:this={painel}>
        {#if aberta && (aberta === 'nova' || atual)}{#key `${aberta} ${atual?.versao}`}<div class="surge"><Frase regra={atual} pecas={v.pecas} numero={atual ? n(atual.id) : 0} onsai={() => (aberta = null)} onvelha={busca} onpronto={(r) => { void busca().then(() => (aberta = r.id)); }} /></div>{/key}{/if}
      </div>
    </div>
  {/if}
</div>
{#if fixa}<Pop titulo="Esta não desliga" de={fixa.de} largura={360} onfecha={() => (fixa = null)}>{#snippet children()}<p>{fixa!.r.frase}</p><p class="apoio porque">{fixa!.r.porque}</p>{/snippet}</Pop>{/if}

<style>
  .duas {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 420px;
    gap: 32px;
    align-items: start;
  }
  .lado {
    position: sticky;
    top: 20px;
    scroll-margin-top: 12px;
  }
  .tit {
    margin: 22px 0 6px;
  }
  .tit h2 {
    font-size: 14px;
  }
  small {
    font-size: 12.5px;
    font-weight: 400;
    color: var(--tinta-2);
  }
  ol li,
  ul li {
    border-top: 1px solid var(--linha);
  }
  ol li {
    display: grid;
    grid-template-columns: 44px minmax(0, 1fr) auto;
    align-items: center;
    margin: 0 -10px;
    padding: 0 6px 0 2px;
    border-radius: 2px;
    background: #fff;
    transition: background-color 180ms;
  }
  ol li.vez {
    border-radius: var(--r);
    background: var(--suave);
  }
  .leva {
    opacity: 0.5;
  }
  .punho {
    align-self: stretch;
    min-height: var(--alvo);
    border-radius: var(--r-p);
    color: var(--tinta-2);
    font-weight: 600;
    cursor: grab;
  }
  .abre {
    min-height: 50px;
    padding: 8px 0;
    text-align: left;
    line-height: 1.4;
  }
  .abre small {
    display: block;
  }
  .off .abre {
    color: var(--tinta-2);
  }
  b {
    font-weight: 600;
  }
  .fixa {
    display: flex;
    gap: 14px;
    align-items: center;
    width: 100%;
  }
  .fixa :global(svg) {
    flex: none;
    color: var(--tinta-3);
  }
  .fixa:hover,
  ol li:not(.vez) .abre:hover {
    color: var(--link);
  }
  .briga {
    display: flex;
    align-items: center;
    gap: 10px;
    grid-column: 1 / -1;
    margin: 0 -4px 8px 0;
    padding: 2px 4px 2px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 13px;
    font-weight: 500;
  }
  .briga .bt {
    color: var(--atencao);
  }
  .nada {
    display: block;
    padding: 18px 10px;
  }
  .porque {
    margin-top: 10px;
  }
  @media (max-width: 1100px) {
    .duas {
      grid-template-columns: minmax(0, 1fr);
    }
    .lado {
      position: static;
      order: -1;
    }
    .lado:empty {
      display: none;
    }
  }
</style>
