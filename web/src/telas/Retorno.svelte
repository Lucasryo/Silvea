<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount, untrack } from 'svelte';
  import EscolheMes from '../dinheiro/EscolheMes.svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { diasDo, mesDe, nomeMes, primeiroDia, ultimoDia } from '../dinheiro/mes';
  import { reais } from '../nucleo/dinheiro';
  import { le } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import Rosto from '../pecas/Rosto.svelte';
  import { escada, frase, TIPOS, type Caso, type Retorno, type Tipo } from '../retorno/regra';

  /** Quanto voltou porque alguém foi atrás. Cada número abre nas pessoas, e a conta aparece contra a mensalidade. */
  let mes = $state(mesDe(sessao.hoje));
  let tipo = $state<Tipo | null>(null);
  let dia = $state<number | null>(null);
  let mostra = $state(12);
  const f = new Fonte<Retorno>(() => le(`/retorno?de=${primeiroDia(mes)}&ate=${ultimoDia(mes)}`));
  $effect(() => {
    void mes;
    untrack(() => {
      dia = null;
      void f.busca();
    });
  });
  onMount(() => vigia(['compromisso', 'caixa', 'orcamento'], f.busca));
  const d = $derived(f.dado);
  /** Zero só aparece se der para fazer alguma coisa. */
  const grupos = $derived((d?.grupos ?? []).filter((g) => g.quantos || TIPOS[g.tipo].vai));
  const dias = $derived(diasDo(mes));
  const e = $derived(d ? escada(d, dias, sessao.hoje, sessao.fuso) : null);
  const temValor = $derived(d?.total.recebido !== null && d?.total.recebido !== undefined);
  const teto = $derived(Math.max(1, (d?.total.recebido ?? 0) * 1.08, (d?.mensalidade ?? 0) * 1.35));
  const maisCasos = $derived(Math.max(1, ...(e?.degraus.map((x) => x.casos.length) ?? [1])));
  const vezes = $derived(d?.mensalidade && d.total.recebido ? Math.floor(d.total.recebido / d.mensalidade) : 0);
  const lista = $derived((d?.casos ?? []).filter((c) => (!tipo || c.tipo === tipo) && (dia === null || partes(c.quando, sessao.fuso).dia === dias[dia])));
  // A linha em degraus: anda reta até o dia, sobe no dia.
  const traco = $derived.by(() => {
    if (!e || !temValor) return { linha: '', area: '' };
    const L = 100 / dias.length;
    let p = 'M0 100';
    e.degraus.forEach((g, i) => (p += ` H${(i + 0.5) * L} V${100 - (g.soma / teto) * 100}`));
    p += ` H${e.degraus.length * L}`;
    return { linha: p, area: `${p} V100 Z` };
  });
  /** No dedo, 31 dias não cabem num toque certo: correr o dedo pelo desenho passa de dia em dia. */
  function corre(ev: PointerEvent & { currentTarget: HTMLElement }): void {
    if (ev.pointerType !== 'touch') return;
    const c = ev.currentTarget.getBoundingClientRect();
    const i = Math.floor(((ev.clientX - c.left) / c.width) * dias.length);
    if (e?.degraus[i]?.casos.length) dia = i;
  }
  const y = (v: number): number => 100 - (v / teto) * 100;
  const abre = (c: Caso): void => rota.vai(c.orcamento_id && sessao.pode('VenderPacote') ? `/orcamentos/${c.orcamento_id}` : c.paciente_id ? `/pacientes/${c.paciente_id}` : `/agenda?dia=${partes(c.quando, sessao.fuso).dia}`);
</script>

<div class="pagina">
  <header class="linha larga quebra topo">
    <div class="cresce"><h1>{d ? frase(d) : 'Retorno'}</h1>
      {#if d && temValor && d.total.recebido}<p class="apoio">{reais(d.total.recebido)} já recebidos.{#if vezes > 1}{' '}Dá para pagar a Silvea {vezes} vezes.{:else if vezes}{' '}A Silvea já se pagou.{/if}</p>{/if}</div>
    <EscolheMes {mes} max={mesDe(sessao.hoje)} onmuda={(m) => (mes = m)} />
  </header>
  {#if f.erro}<p class="erro" role="alert">{f.erro} <button class="bt link" onclick={f.busca}>Tentar de novo</button></p>{/if}

  {#if d && e}
    {#if d.grupos.some((g) => g.quantos)}
    <section class={['bandeja', { indo: f.indo }]}>
      <header><span class="cresce">{temValor ? 'O que foi somando' : 'Quem voltou'} em {nomeMes(mes)}</span>{#if dia !== null}<button class="bt solto" onclick={() => (dia = null)}>Ver o mês todo</button>{/if}</header>
      <div class="miolo desenho" style:--n={dias.length}>
        {#key mes}
          {#if temValor}
            <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true"><path class="area" d={traco.area} /><path class="linha-soma" d={traco.linha} /></svg>
            {#if d.mensalidade}<p class={['mensal', { longe: e.pagou >= 0 && e.pagou < dias.length / 2 }]} style:top="calc({y(d.mensalidade)} * var(--alto) / 100)"><span><span class={{ 'larga-so': e.pagou >= 0 }}>Mensalidade</span><span class="larga-so">{' da Silvea'}</span><span class={{ 'larga-so': e.pagou >= 0 }}>{', '}</span>{reais(d.mensalidade)}</span></p>{/if}
            {#if e.pagou >= 0}{const lado = $derived(((e.pagou + 0.5) / dias.length) * 100)}<p class="pagou" style:left="{lado}%" style:top="calc({y(e.degraus[e.pagou]!.soma)} * var(--alto) / 100)"><i></i><span style:translate="-{lado}% 0">Pagou o mês no dia {Number(dias[e.pagou]!.slice(8))}</span></p>{/if}
          {/if}
        {/key}
        <div class="dias" role="group" aria-label="Dias do mês" onpointermove={corre}>
          {#each dias as dd, i (dd)}
            {const g = $derived(e.degraus[i])}
            <button class={{ vez: dia === i, futuro: !g, apaga: dia !== null && dia !== i }} disabled={!g?.casos.length} aria-pressed={dia === i} aria-label="Dia {i + 1}, {g?.casos.length ? plural(g.casos.length, pal.pessoa, pal.pessoas) : 'ninguém'}" onclick={() => (dia = dia === i ? null : i)}>
              <span class="pilha-casos" style:--h="{Math.min(9, 54 / maisCasos)}px">{#each g?.casos ?? [] as c, n (n)}<i class={['t', c.tipo, { some: tipo && tipo !== c.tipo }]} style:--i={i + n}></i>{/each}</span>
              <small><span>{i + 1}</span></small>
            </button>
          {/each}
        </div>
      </div>
    </section>
    {:else}{#await import('../pecas/Previa.svelte') then { default: Previa }}<Previa ver="retorno" titulo="Quem voltou por causa da equipe" texto="Cada pessoa da espera que ocupou uma vaga, cada orçamento parado que fechou. A conta se faz sozinha." botao={grupos[0] && TIPOS[grupos[0].tipo].botao} onfaz={() => rota.vai(TIPOS[grupos[0]!.tipo].vai)} />{/await}{/if}

    <div class="motivos" role="group" aria-label="Por que voltaram">
      {#each grupos as g (g.tipo)}
        {const t = $derived(TIPOS[g.tipo])}
        <button class={{ vez: tipo === g.tipo }} aria-pressed={g.quantos ? tipo === g.tipo : undefined} onclick={() => { if (!g.quantos) return rota.vai(t.vai); tipo = tipo === g.tipo ? null : g.tipo; mostra = 12; }}>
          <span class="linha"><i class={['t', g.tipo]}></i><b class="cresce">{t.t}</b><strong>{g.quantos}</strong></span>
          <small>{t.diz}.</small>
          {#if g.recebido}<em>{reais(g.recebido)}</em>{:else if !g.quantos}<em class="vai">{t.botao}</em>{/if}
        </button>
      {/each}
    </div>

    {#if d.grupos.some((g) => g.quantos)}
    <div class="linha larga"><h2>{tipo ? TIPOS[tipo].t : 'Todo mundo que voltou'}{dia === null ? '' : `, dia ${dia + 1}`}</h2>{#if tipo && TIPOS[tipo].vai}<button class="bt" onclick={() => rota.vai(TIPOS[tipo!].vai)}>{TIPOS[tipo].botao}</button>{/if}</div>
    {#if lista.length}
      <table class="tabela">
        <thead><tr><th>Quem</th><th class="larga-so">Por quê</th><th>O que foi feito</th><th>{tipo === 'orcamento' ? 'Fechou' : 'Veio'}</th>{#if temValor}<th class="n">Recebido</th>{/if}</tr></thead>
        <tbody>
          {#each lista.slice(0, mostra) as c, i (c.compromisso_id ?? c.orcamento_id ?? i)}
            <tr><td><button class="quem" onclick={() => abre(c)}><Rosto nome={c.paciente ?? pal.Um} t={28} /><span><b>{c.paciente ?? pal.Um}</b>{#if c.profissional}<small>{c.profissional}</small>{/if}</span></button></td>
              <td class="larga-so"><span class="linha"><i class={['t', c.tipo]}></i>{TIPOS[c.tipo].t}</span></td>
              <td>{TIPOS[c.tipo].foi} em {diaCurto(partes(c.desde, sessao.fuso).dia)}</td><td>{diaCurto(partes(c.quando, sessao.fuso).dia)}</td>
              {#if temValor}<td class="n">{#if c.recebido}{reais(c.recebido)}{:else}<span class="sem">nada lançado</span>{/if}</td>{/if}</tr>
          {/each}
        </tbody>
      </table>
      {#if lista.length > mostra}<button class="bt todo" onclick={() => (mostra += 40)}>Mostrar mais {Math.min(40, lista.length - mostra)}</button>{/if}
    {:else}<p class="apoio nada">{tipo ? TIPOS[tipo].vazio : 'Quando alguém da espera ocupar uma vaga, ou um orçamento parado fechar, aparece aqui.'}</p>{/if}
    {/if}
    <p class="miudo"> Conta só quem veio ou fechou, uma vez por {pal.ato}. Parte dessas pessoas talvez viesse sozinha: isto mostra o que aconteceu depois que a equipe agiu.{d.cortada ? ' A lista mostra os 300 mais recentes; os totais contam todos.' : ''}</p>
  {/if}
</div>

<style>
  .pagina {
    --alto: 190px;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-content: start;
    gap: 16px;
  }
  .indo {
    opacity: 0.6;
    transition: opacity 200ms;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .desenho {
    position: relative;
    padding: 0;
    overflow: hidden;
  }
  svg {
    position: absolute;
    inset: 0 0 auto;
    width: 100%;
    height: var(--alto);
  }
  .area {
    fill: var(--suave);
    animation: aparece 900ms var(--curva) 300ms backwards;
  }
  .linha-soma {
    fill: none;
    stroke: var(--cor);
    stroke-width: 2;
    vector-effect: non-scaling-stroke;
    animation: risca 1100ms var(--curva) backwards;
  }
  @keyframes risca {
    from {
      clip-path: inset(0 100% 0 0);
    }
    to {
      clip-path: inset(0);
    }
  }
  @keyframes aparece {
    from {
      opacity: 0;
    }
  }
  .mensal {
    position: absolute;
    inset-inline: 0;
    border-top: 1px dashed var(--tinta-3);
    pointer-events: none;
  }
  .mensal > span {
    position: absolute;
    left: 14px;
    bottom: 3px;
    padding: 0 4px;
    background: color-mix(in srgb, var(--papel) 85%, transparent);
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  /* Pagou cedo: o balão fica à esquerda e o nome da linha vai para a direita. */
  .mensal.longe > span {
    left: auto;
    right: 4px;
  }
  .pagou {
    position: absolute;
    z-index: 2;
    pointer-events: none;
    animation: aparece 300ms 900ms backwards;
  }
  /* A gota da marca marca o instante: é o único âmbar da tela. */
  .pagou i {
    position: absolute;
    left: -8px;
    top: -8px;
    width: 16px;
    height: 16px;
    border: 3px solid var(--papel);
    border-radius: 50%;
    background: var(--ambar);
    box-shadow: 0 0 0 1px rgb(27 23 18 / 0.25);
    animation: cai 620ms var(--curva) 900ms backwards;
  }
  @keyframes cai {
    from {
      transform: translateY(-60px) scale(0.6);
      opacity: 0;
    }
  }
  .pagou span {
    position: absolute;
    left: 0;
    top: -42px;
    padding: 4px 10px;
    border-radius: var(--r);
    background: var(--tinta);
    color: var(--papel);
    font-size: 12.5px;
    font-weight: 550;
    white-space: nowrap;
  }
  .dias {
    position: relative;
    touch-action: pan-y;
    display: grid;
    grid-template-columns: repeat(var(--n), minmax(0, 1fr));
    padding-top: calc(var(--alto) - 62px);
  }
  .dias button {
    display: grid;
    align-content: end;
    height: 90px;
    transition: opacity 180ms, background-color 160ms;
  }
  .dias button:not(:disabled):hover,
  .dias .vez {
    background: linear-gradient(transparent, rgb(249 181 43 / 0.1));
  }
  .dias .apaga {
    opacity: 0.45;
  }
  .dias small {
    /* Dois algarismos passam da coluna no celular: sobram por igual dos dois lados. */
    margin-inline: -4px;
    padding: 5px 0 7px;
    border-top: 1px solid var(--linha);
    color: var(--tinta-3);
    font-size: 12px;
    text-align: center;
  }
  .dias .futuro small {
    color: var(--linha-forte);
  }
  .pilha-casos {
    display: grid;
    justify-items: center;
    gap: 1.5px;
  }
  .pilha-casos .t {
    width: min(16px, 72%);
    height: calc(var(--h) - 1.5px);
    border-radius: 2px;
    animation: pousa 380ms var(--curva) calc(var(--i) * 18ms) backwards;
    transition: opacity 180ms;
  }
  .pilha-casos .some {
    opacity: 0.15;
  }
  @keyframes pousa {
    from {
      transform: translateY(-18px);
      opacity: 0;
    }
  }
  .t {
    flex: none;
    width: 10px;
    height: 10px;
    border-radius: 3px;
    background: var(--c);
  }
  .espera {
    --c: var(--cor);
  }
  .campanha {
    --c: #3b6fb6;
  }
  .falta {
    --c: #b4532a;
  }
  .contato {
    --c: #7a5ba8;
  }
  .orcamento {
    --c: #8a8375;
  }
  .motivos {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  .motivos button {
    display: grid;
    align-content: start;
    gap: 4px;
    padding: 12px 14px;
    border-left: 1px solid var(--linha);
    text-align: left;
    transition: background-color 150ms;
  }
  .motivos button:first-child {
    border-left: 0;
  }
  .motivos button:hover {
    background: var(--nevoa);
  }
  .motivos .vez {
    background: var(--suave);
  }
  .motivos .linha {
    gap: 8px;
    font-size: 13px;
  }
  strong {
    font-size: 19px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  em {
    font-size: 13px;
    font-style: normal;
    font-weight: 550;
  }
  .vai {
    color: var(--link);
  }
  .motivos button:hover .vai {
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .sem {
    color: var(--tinta-3);
    font-size: 13px;
  }
  h2 {
    font-size: 15px;
  }
  .quem {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: var(--alvo);
    text-align: left;
  }
  .quem:hover b {
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  td .linha {
    gap: 8px;
  }
  .n {
    text-align: right;
  }
  .nada {
    padding: 22px;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r-g);
    text-align: center;
  }
  .miudo :global(svg) {
    position: static;
    display: inline;
    width: 16px;
    height: 16px;
    vertical-align: -3px;
  }
  @media (max-width: 860px) {
    .motivos {
      grid-template-columns: 1fr;
    }
    .motivos button {
      border-left: 0;
      border-top: 1px solid var(--linha);
    }
    .motivos button:first-child {
      border-top: 0;
    }
    .larga-so {
      display: none;
    }
    .topo > .cresce {
      flex-basis: 100%;
    }
    .dias small {
      font-size: 12px;
    }
    /* De cinco em cinco cabe em letra que se lê. O número some, a linha de baixo fica. */
    .dias button:not(:nth-child(5n)) small span {
      visibility: hidden;
    }
  }
  @media (max-width: 420px) {
    .tabela :is(th, td) {
      padding-inline: 7px;
      white-space: normal;
    }
    .quem :global(.rosto) {
      display: none;
    }
  }
</style>
