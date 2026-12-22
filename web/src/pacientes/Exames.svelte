<script lang="ts">
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio } from '../nucleo/tempo';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { faz } from './diz';
  import { altura, dizFaixa, dizValor, temFaixa, type Exame, type Ponto, type Serie } from './exames';
  import Pop from '../pecas/Pop.svelte';
  import Resultado from './Resultado.svelte';

  /**
   * Todos os exames no mesmo tempo, um embaixo do outro. A fita é sempre a faixa que o próprio laudo traz,
   * na mesma altura em todas as linhas: o que sai dela salta aos olhos, sem ninguém interpretar nada.
   * Passar por cima de um dia mostra o valor de todos naquele dia.
   */
  const { id, vez, onmudou }: { id: Id; vez: number; onmudou: () => void } = $props();
  let l = $state.raw<Serie[] | null>(null);
  let erro = $state('');
  let tudo = $state(false);
  let dia = $state('');
  let fora = $state.raw<Origem | null>(null);
  let pop = $state.raw<{ s: Serie | null; de: Origem } | null>(null);
  $effect(() => {
    void vez;
    le<{ itens: Serie[] }>(`/pacientes/${id}/exames/no-tempo`).then((r) => { l = r.itens; erro = ''; }, (e: unknown) => (erro = recado(e)));
  });
  const ultimo = (s: Serie): Ponto => s.pontos[s.pontos.length - 1]!;
  // Fora da faixa vem antes. Depois, o mais recente.
  const ordem = $derived([...(l ?? [])].sort((a, b) => Number(foraDe(ultimo(b))) - Number(foraDe(ultimo(a))) || (ultimo(a).feito_em < ultimo(b).feito_em ? 1 : -1)));
  function foraDe(p: Ponto): boolean {
    return p.fora === 'acima' || p.fora === 'abaixo';
  }
  const vista = $derived(tudo ? ordem : ordem.slice(0, 7));
  const dias = $derived([...new Set((l ?? []).flatMap((s) => s.pontos.map((p) => p.feito_em)))].sort());
  const [t0, t1] = $derived.by(() => {
    const a = Date.parse(dias[0] ?? sessao.hoje), b = Date.parse(dias[dias.length - 1] ?? sessao.hoje);
    return a === b ? [a - 1, b + 1] : [a, b];
  });
  const x = (d: string): number => 3 + ((Date.parse(d) - t0) / (t1 - t0)) * 94;
  /** Os dias que cabem escritos em cima, sem um encostar no outro. O primeiro e o último sempre. */
  const marcas = $derived.by(() => {
    const m: string[] = [];
    for (const d of [...dias].reverse()) if (!m.length || x(m[m.length - 1]!) - x(d) > 24) m.push(d);
    return m.reverse();
  });
  const noDia = (s: Serie): Ponto => (dia ? s.pontos.find((p) => p.feito_em === dia) : undefined) ?? ultimo(s);
  function aponta(e: PointerEvent): void {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const px = ((e.clientX - r.x) / r.width) * 100;
    dia = dias.reduce((a, b) => (Math.abs(x(b) - px) < Math.abs(x(a) - px) ? b : a), dias[0]!);
  }
  const caminho = (s: Serie): string => altura(s).map((y, i) => (y === null ? '' : `${x(s.pontos[i]!.feito_em)},${100 - y}`)).filter(Boolean).join(' ');
  function entrou(e: Exame): void {
    onmudou();
    avisos.mostra(`${e.nome} entrou na linha do tempo.`, () => void pede('POST', `/exames/${e.id}/retirar`, { versao: e.versao, motivo: 'Desfeito logo depois de guardar' }).then(onmudou, (x: unknown) => avisos.ruim(recado(x))));
  }
</script>

<section class="sobe" aria-label="Resultados de exame">
  <header class="linha larga"><h3>Resultados no tempo</h3>{#if sessao.pode('EditarProntuario')}<button class="bt solto" onclick={(e) => (pop = { s: null, de: origemDe(e) })}><Icone nome="mais" t={16} />Resultado</button>{/if}</header>
  {#if vista.length}
    <div class="topo" aria-hidden="true"><span></span><span class="dias">{#each marcas as d (d)}<i style:left="{x(d)}%" class={{ vez: d === dia }}>{diaCheio(d).slice(3)}</i>{/each}</span><span class="qual">{dia ? diaCheio(dia) : 'último'}</span></div>
    <ul onpointerleave={() => (dia = '')}>
      {#each vista as s, i (s.nome + s.unidade)}{const p = $derived(noDia(s))}{const h = $derived(altura(s))}
        <li class="sobe" style:--i={Math.min(i, 7)}><button onclick={(e) => (pop = { s, de: origemDe(e) })} aria-label="{s.nome}: {dizValor(ultimo(s))} {s.unidade ?? ''}{ultimo(s).fora ? `, ${ultimo(s).fora} da faixa` : ''}, {faz(ultimo(s).feito_em, sessao.hoje)}. Abrir">
          <span class="nome">{s.nome}</span>
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <span class="risco" onpointermove={aponta}>
            {#if s.pontos.some(temFaixa)}<span class="fita"></span>{/if}
            {#if dia}<span class="fio" style:left="{x(dia)}%"></span>{/if}
            <svg viewBox="0 0 100 100" aria-hidden="true" preserveAspectRatio="none"><polyline points={caminho(s)} /></svg>
            {#each s.pontos as q, j (q.exame_id + j)}<i class={{ fora: foraDe(q), palavra: h[j] === null, vez: q === p && dia }} style:left="{x(q.feito_em)}%" style:top="{100 - (h[j] ?? 50)}%"></i>{/each}
          </span>
          <span class={['quanto', { apagado: dia && p.feito_em !== dia }]}><b>{dizValor(p)}<small>{s.unidade ?? ''}</small></b>
            {#if foraDe(p)}<em><Icone nome={p.fora === 'acima' ? 'cima' : 'baixo'} t={14} />{p.fora}</em>{:else if p.fora}<small>na faixa</small>{:else if dizFaixa(p)}<small>{dizFaixa(p)}</small>{/if}</span>
        </button></li>
      {/each}
    </ul>
    <div class="linha larga pe"><p class="miudo"><i class="mostra"></i>faixa escrita no laudo. É conta, não é leitura médica.</p>{#if ordem.length > 7}<button class="bt solto" onclick={() => (tudo = !tudo)}>{tudo ? 'Ver menos' : `Ver os ${ordem.length}`}</button>{/if}</div>
  {:else if l}<p class="apoio">Nenhum resultado escrito. Cole as linhas do laudo e elas viram história aqui.</p>{/if}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  <button class="bt solto tirados" onclick={(e) => (fora = origemDe(e))}>Exames retirados</button>
</section>
{#if fora}{#await import('./PopRetirados.svelte') then { default: PopRetirados }}<PopRetirados paciente={id} de={fora!} onfecha={() => (fora = null)} {onmudou} />{/await}{/if}
{#if pop?.s}{#await import('./PopExame.svelte') then { default: PopExame }}<PopExame paciente={id} serie={pop!.s!} de={pop!.de} onfecha={() => (pop = null)} {onmudou} />{/await}
{:else if pop}<Pop titulo="Resultado de exame" de={pop.de} largura={460} onfecha={() => (pop = null)}>{#snippet children(fecha)}<Resultado {id} onpronto={(e) => { entrou(e); fecha(); }} />{/snippet}</Pop>{/if}

<style>
  header {
    min-height: var(--alvo);
  }
  header .bt {
    margin-right: -8px;
    color: var(--link);
  }
  .topo,
  li button {
    display: grid;
    grid-template-columns: minmax(96px, 24%) minmax(0, 1fr) 116px;
    gap: 14px;
    align-items: center;
  }
  .dias {
    position: relative;
    height: 22px;
    color: var(--tinta-3);
    font-size: 12px;
  }
  .dias i {
    position: absolute;
    transform: translateX(-50%);
    font-style: normal;
    white-space: nowrap;
  }
  .dias i:last-child {
    transform: translateX(-80%);
  }
  .dias i:first-child:not(:last-child) {
    transform: translateX(-20%);
  }
  .dias i.vez {
    color: var(--tinta);
    font-weight: 600;
  }
  .qual {
    color: var(--tinta-3);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  li {
    border-top: 1px solid var(--linha);
  }
  li button {
    width: 100%;
    min-height: 50px;
    text-align: left;
  }
  li button:hover .nome {
    color: var(--link);
  }
  .nome {
    font-weight: 600;
    overflow-wrap: anywhere;
    line-height: 1.25;
  }
  .risco {
    position: relative;
    height: 58px;
    touch-action: pan-y;
  }
  .fita {
    position: absolute;
    inset: 30% 0;
    border-radius: 6px;
    background: var(--suave);
  }
  .fio {
    position: absolute;
    inset: 0 auto;
    width: 1px;
    background: var(--tinta-3);
  }
  .risco svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  polyline {
    fill: none;
    stroke: var(--cor);
    stroke-width: 2;
    stroke-linejoin: round;
    vector-effect: non-scaling-stroke;
  }
  .risco i {
    position: absolute;
    width: 10px;
    height: 10px;
    margin: -5px;
    border: 2px solid var(--folha, Canvas);
    border-radius: 50%;
    background: var(--cor);
    transition: transform 180ms var(--curva);
  }
  .risco i.fora {
    width: 13px;
    height: 13px;
    margin: -6.5px;
    border: 3px solid var(--atencao);
    background: var(--folha, Canvas);
  }
  .risco i.palavra {
    border-radius: 3px;
  }
  .risco i.vez {
    transform: scale(1.5);
  }
  .quanto {
    line-height: 1.25;
    font-variant-numeric: tabular-nums;
  }
  .quanto.apagado {
    opacity: 0.45;
  }
  .quanto b {
    display: block;
    font-size: 15px;
    font-weight: 600;
  }
  .quanto small {
    color: var(--tinta-2);
    font-size: 12px;
    font-weight: 400;
  }
  .quanto b small {
    margin-left: 4px;
  }
  em {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    color: var(--atencao);
    font-size: 12.5px;
    font-style: normal;
    font-weight: 600;
  }
  .tirados {
    margin-left: -18px;
    color: var(--tinta-2);
    font-weight: 500;
  }
  .pe {
    border-top: 1px solid var(--linha);
    padding-top: 10px;
  }
  .mostra {
    display: inline-block;
    width: 22px;
    height: 10px;
    margin-right: 7px;
    border-radius: 3px;
    background: var(--suave);
    outline: 1px solid var(--linha);
  }
  @media (max-width: 560px) {
    .topo,
    li button {
      grid-template-columns: minmax(0, 1fr) 104px;
      gap: 2px 12px;
    }
    .topo span:first-child {
      display: none;
    }
    li button {
      padding: 10px 0;
    }
    .nome {
      grid-column: 1 / -1;
    }
  }
</style>
