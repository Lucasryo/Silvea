<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { busca, le, recado } from '../nucleo/api';
  import { centoCheio, reais } from '../nucleo/dinheiro';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, duracao, horaDe, partes, SEMANA, somaDias } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { AgendaResposta, Centavos, Espera, Id, Instante } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Segmento from '../pecas/Segmento.svelte';
  import { agenda } from './estado.svelte';
  import { deCadaDez, parado, parte, passo, perdidoMarcado, peso, pior, proximo, serve, soma, type Celula, type Mapa, type Olha } from './vaza';

  /**
   * Onde a agenda vaza: a semana de sempre, com cada hora pintada pelo tempo que se perde nela. Tocar numa hora abre a
   * conta dela e leva à lista de espera para a próxima vez em que ela estiver livre.
   */
  const { R = reais }: { R?: (v: Centavos) => string } = $props();
  let semanas = $state<'4' | '8' | '12'>('8');
  let prof = $state<Id>('');
  let olha = $state<Olha>('tudo');
  let m = $state.raw<Mapa | null>(null);
  let erro = $state('');
  let lendo = $state(false);
  $effect(() => {
    const q = busca({ de: somaDias(sessao.hoje, -7 * Number(semanas)), ate: somaDias(sessao.hoje, -1), profissional_id: prof });
    let vale = true;
    lendo = true;
    le<Mapa>(`/agenda/vazamento${q}`).then((r) => { if (vale) { m = r; erro = ''; } }, (e: unknown) => { if (vale) erro = recado(e); }).finally(() => { if (vale) lendo = false; });
    return () => void (vale = false);
  });
  const v = $derived(m?.celulas ?? []);
  const dias = $derived([1, 2, 3, 4, 5, 6, 0].filter((d) => v.some((x) => x.dia === d && x.conta.aberto_min)));
  const horas = $derived.by(() => {
    const h = v.filter((x) => x.conta.aberto_min).map((x) => x.hora);
    return h.length ? Array.from({ length: Math.max(...h) - Math.min(...h) + 1 }, (_, i) => Math.min(...h) + i) : [];
  });
  const em = (d: number, h: number): Celula | undefined => v.find((x) => x.dia === d && x.hora === h && x.conta.aberto_min > 0);
  const maior = $derived(Math.max(0.05, ...v.filter((x) => x.conta.aberto_min).map((x) => parte(x, olha))));
  const piores = $derived(pior(v.filter((x) => x.conta.aberto_min), olha));
  let tocada = $state<string>('');
  const chave = (x: { dia: number; hora: number }): string => `${x.dia}.${x.hora}`;
  const viva = $derived(v.find((x) => chave(x) === tocada && x.conta.aberto_min) ?? piores[0]);
  const t = $derived(soma(v));
  const nome = (x: { dia: number; hora: number }): string => `${SEMANA[x.dia]}, das ${x.hora}h às ${x.hora + 1}h`;
  const OLHA: { v: Olha; t: string }[] = [{ v: 'tudo', t: 'Tudo' }, { v: 'vazio', t: 'Vazio' }, { v: 'falta', t: 'Falta' }, { v: 'desmarcou', t: 'Desmarcou' }, { v: 'atraso', t: 'Atraso' }];
  /** Estimativa não tem centavo: arredonda para `u` reais. */
  const perto = (v: Centavos, u = 1): Centavos => Math.round(v / (u * 100)) * u * 100;
  const horas10 = (min: number): string => (min >= 60 ? plural(Math.round(min / 60), 'hora parada', 'horas paradas') : `${min} minutos parados`);
  const dura = (min: number): string => (min >= 60 ? `${Math.round(min / 60)} h` : `${min} min`);
  const linhas = $derived(viva ? [
    { t: 'Ficou vazio', min: viva.conta.vazio_min, s: '', v: 0 },
    { t: 'Faltou', min: viva.conta.falta_min, s: viva.conta.faltas ? plural(viva.conta.faltas, pal.pessoa, pal.pessoas) : '', v: viva.valor?.falta },
    { t: 'Desmarcou em cima da hora', min: viva.conta.desmarcou_min, s: viva.conta.desmarcados ? plural(viva.conta.desmarcados, pal.pessoa, pal.pessoas) : '', v: viva.valor?.desmarcou },
  ] : []);

  // As setas andam pela grade, como numa planilha.
  let grade = $state<HTMLElement>();
  function anda(e: KeyboardEvent, d: number, h: number): void {
    const passoDe = { ArrowRight: [1, 0], ArrowLeft: [-1, 0], ArrowDown: [0, 1], ArrowUp: [0, -1] }[e.key];
    if (!passoDe) return;
    e.preventDefault();
    let [i, j] = [dias.indexOf(d) + passoDe[0]!, horas.indexOf(h) + passoDe[1]!];
    while (dias[i] !== undefined && horas[j] !== undefined && !em(dias[i]!, horas[j]!)) [i, j] = [i + passoDe[0]!, j + passoDe[1]!];
    if (dias[i] === undefined || horas[j] === undefined) return;
    tocada = `${dias[i]}.${horas[j]}`;
    grade?.querySelector<HTMLElement>(`[data-c="${tocada}"]`)?.focus();
  }

  let indo = $state(false);
  let sem = $state('');
  let pop = $state.raw<{ de: Origem; cabe: { nome: string; ids: Id[]; marca: (e: Espera) => void }; outro: () => void } | null>(null);
  $effect(() => {
    void viva;
    sem = '';
  });
  async function abre(e: MouseEvent): Promise<void> {
    if (!viva) return;
    const de = origemDe(e);
    indo = true;
    const lido = await le<AgendaResposta>(`/agenda?de=${sessao.hoje}&ate=${somaDias(sessao.hoje, 28)}`).catch(() => null);
    await agenda.buscaEspera();
    indo = false;
    if (!lido) return void (sem = 'Não deu para ler a agenda agora.');
    const x = proximo(viva.dia, viva.hora, lido.profissionais.filter((p) => !prof || p.id === prof), lido, sessao.hoje, 4, sessao.fuso, sessao.agora);
    if (!x) return void (sem = 'Nas próximas quatro semanas esta hora já está tomada. Bom sinal.');
    const p = { prof: x.profissional_id, inicio: x.inicio };
    const ids = serve(agenda.espera, x.inicio, agenda.prof(x.profissional_id), sessao.fuso, x.cabe_min).map((e) => e.id);
    pop = { de, outro: () => marca(p, null), cabe: { nome: `Quem pode vir ${diaFalado(partes(x.inicio, sessao.fuso).dia, sessao.hoje)} às ${horaDe(x.inicio, sessao.fuso)}`, ids, marca: (e) => marca(p, e.paciente, e.tipo_id, e.id) } };
  }
  function marca(p: { prof: Id; inicio: Instante }, paciente: { id: Id; nome: string } | null, tipo_id?: Id, espera_id?: Id): void {
    pedidos.marcar = { paciente, ...(tipo_id && { tipo_id }), ...(espera_id && { espera_id }), vaga: { profissional_id: p.prof, inicio: p.inicio } };
    rota.vai('/agenda');
  }
</script>

<div class={['vaza', { lendo: lendo && m }]}>
  <div class="linha quebra filtros">
    <Segmento nome="Período" opcoes={[{ v: '4', t: '4 semanas' }, { v: '8', t: '8 semanas' }, { v: '12', t: '12 semanas' }]} valor={semanas} onmuda={(x) => (semanas = x)} />
    {#if agenda.profissionais.length > 1}<select class="entrada" aria-label="De quem" bind:value={prof}><option value="">Todo mundo</option>{#each agenda.profissionais as p (p.id)}<option value={p.id}>{p.nome}</option>{/each}</select>{/if}
  </div>
  {#if erro}<p class="erro" role="alert">{erro}</p>
  {:else if m && !horas.length}<p class="apoio">Ainda não há agenda aberta neste período para comparar.</p>
  {:else if m}
    <p class="fala"><b>{deCadaDez(parado(t), t.aberto_min)}</b> {#if piores[0]}{alta(nome(piores[0]))} é onde mais {olha === 'atraso' ? 'atrasa' : 'vaza'}{olha === 'atraso' ? '' : `: ${horas10(peso(piores[0], olha))} em ${semanas} semanas`}.{/if}
      {#if m.hora_vale}{#if perdidoMarcado(v)}O que estava marcado e não veio somava {R(perto(perdidoMarcado(v)))}.{' '}{/if}Cada hora vazia que encher traz perto de {R(perto(m.hora_vale))}, o que a hora atendida rendeu.{/if}</p>
    <div class="rola"><Segmento nome="O que olhar" opcoes={OLHA} valor={olha} onmuda={(x) => (olha = x)} /></div>
    <div class="dois">
      <div>
        <div class="grade" bind:this={grade} role="grid" aria-label="Dia da semana por hora" style:--n={dias.length}>
          <div role="row" class="cabeca"><span role="columnheader" class="so-leitor">Hora</span><i></i>{#each dias as d (d)}<span role="columnheader">{SEMANA[d]!.slice(0, 3)}</span>{/each}</div>
          {#each horas as h (h)}
            <div role="row">
              <span role="rowheader">{h}h</span>
              {#each dias as d (d)}
                {const x = $derived(em(d, h))}
                {#if x}
                  {const lugar = $derived(piores.findIndex((p) => p === x))}
                  <button role="gridcell" data-c={chave(x)} class="p{passo(parte(x, olha), maior)}" aria-selected={x === viva} tabindex={x === viva ? 0 : -1} aria-label="{nome(x)}: {centoCheio(parte(x, olha) * 10_000)} {olha === 'atraso' ? 'começaram atrasados' : 'do tempo perdido'}" onclick={() => (tocada = chave(x))} onkeydown={(e) => anda(e, d, h)}>{#if lugar >= 0}<b>{centoCheio(parte(x, olha) * 10_000)}</b>{/if}</button>
                {:else}<span role="gridcell" class="fora" aria-label="Fechado"></span>{/if}
              {/each}
            </div>
          {/each}
        </div>
        <p class="escala" aria-hidden="true"><span>Nada perdido</span>{#each [0, 1, 2, 3, 4, 5] as n (n)}<i class="p{n}"></i>{/each}<span>{centoCheio(maior * 10_000)}</span></p>
      </div>
      {#if viva}{#key chave(viva)}
        <section class="conta" aria-live="polite">
          <h3>{alta(nome(viva))}</h3>
          <p class="miudo">{dura(viva.conta.aberto_min)} de agenda aberta em {semanas} semanas, {dura(viva.conta.usado_min)} com gente.</p>
          <ul>
            {#each linhas as l, i (l.t)}<li style:--i={i}><span class="cresce">{l.t}{#if l.s}<small>{l.s}</small>{/if}</span><strong>{duracao(l.min)}{#if l.v}<small>{R(perto(l.v))}</small>{/if}</strong><i style:--v={l.min / Math.max(1, viva.conta.aberto_min)}></i></li>{/each}
            {#if viva.conta.atrasados}<li><span class="cresce">Começou atrasado<small>{viva.conta.atrasados} de {plural(viva.conta.vieram, 'atendimento', 'atendimentos')}</small></span><strong>{duracao(Math.round(viva.conta.atraso_min / viva.conta.atrasados))}<small>em média</small></strong></li>{/if}
          </ul>
          {#if perdidoMarcado([viva])}<p class="miudo">O que estava marcado aqui e não veio somava {R(perto(perdidoMarcado([viva])))}.</p>{/if}
          {#if sessao.pode('EditarAgenda')}<button class="bt" disabled={indo} onclick={abre}>Ver quem cabe na próxima {SEMANA[viva.dia]}</button>{/if}
          {#if sem}<p class="miudo" role="status">{sem}</p>{/if}
        </section>
      {/key}{/if}
    </div>
  {:else}<div class="osso" aria-hidden="true"></div>{/if}
</div>

{#if pop}{#key pop}{const x = $derived(pop)}{#await import('./PopEspera.svelte') then { default: PopEspera }}<PopEspera de={x.de} cabe={x.cabe} outro={x.outro} onfecha={() => (pop = null)} onacha={() => {}} />{/await}{/key}{/if}

<style>
  .vaza {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 14px;
    transition: opacity 180ms;
  }
  .lendo {
    opacity: 0.6;
  }
  .filtros select {
    width: auto;
    max-width: 100%;
  }
  .fala {
    max-width: 68ch;
    color: var(--tinta-2);
  }
  .fala b {
    color: var(--tinta);
    font-weight: 600;
  }
  .rola {
    overflow-x: auto;
    scrollbar-width: none;
  }
  .dois {
    display: grid;
    grid-template-columns: minmax(0, 1.35fr) minmax(240px, 1fr);
    gap: 24px;
    align-items: start;
  }
  .grade {
    display: grid;
    gap: 2px;
  }
  .grade > div {
    display: grid;
    grid-template-columns: 34px repeat(var(--n), minmax(0, 1fr));
    gap: 2px;
  }
  .cabeca i {
    display: block;
  }
  .cabeca span:not(.so-leitor) {
    padding-bottom: 2px;
    text-align: center;
  }
  .grade span {
    align-self: center;
    color: var(--tinta-3);
    font-size: 12.5px;
    font-variant-numeric: tabular-nums;
  }
  [role='gridcell'] {
    min-height: 34px;
    border-radius: 5px;
  }
  .grade button {
    position: relative;
    font-size: 12px;
    text-align: center;
    transition: background-color 260ms, box-shadow 180ms;
  }
  .grade button b {
    font-weight: 600;
  }
  .grade button:hover {
    box-shadow: inset 0 0 0 1px var(--tinta-3);
  }
  .grade button[aria-selected='true'] {
    box-shadow: 0 0 0 2px var(--papel), 0 0 0 4px var(--tinta);
    z-index: 1;
  }
  .fora {
    align-self: stretch;
    background: repeating-linear-gradient(135deg, transparent 0 5px, var(--linha) 5px 6px);
  }
  /* Um tom só, do quase branco ao cobre de atenção. O texto escuro vai até o terceiro passo. */
  .p0 {
    background: var(--bandeja);
  }
  .p1 {
    background: var(--calor-1, #f8e7de);
  }
  .p2 {
    background: var(--calor-2, #efc9b5);
  }
  .p3 {
    background: var(--calor-3, #e0a183);
  }
  .p4 {
    background: var(--calor-4, #c26c40);
    color: var(--tinta);
  }
  .p5 {
    background: var(--atencao);
    color: var(--papel);
  }
  .escala {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 3px;
    margin-top: 10px;
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  .escala i {
    width: 18px;
    height: 10px;
    border-radius: 3px;
  }
  .escala span:first-child {
    margin-right: 5px;
  }
  .escala span:last-child {
    margin-left: 5px;
  }
  .conta {
    display: grid;
    gap: 10px;
    justify-items: start;
    padding: 16px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g, 14px);
    animation: sobe 260ms var(--curva);
  }
  h3 {
    font-size: 15px;
    font-weight: 600;
  }
  .conta ul {
    width: 100%;
  }
  .conta li {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 0 12px;
    padding: 8px 0;
  }
  .conta li + li {
    border-top: 1px solid var(--linha);
  }
  .conta small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 400;
  }
  .conta strong {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    text-align: right;
  }
  .conta li i {
    flex-basis: 100%;
    height: 4px;
    margin-top: 6px;
    border-radius: 4px;
    background: linear-gradient(90deg, var(--atencao) calc(var(--v) * 100%), var(--linha) 0);
  }
  .osso {
    height: 340px;
    border-radius: var(--r);
    background: var(--bandeja);
  }
  @media (max-width: 900px) {
    .dois {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  @media (pointer: coarse) {
    [role='gridcell'] {
      min-height: 44px;
    }
  }
</style>
