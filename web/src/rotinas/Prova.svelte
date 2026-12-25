<script lang="ts">
  import { untrack } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { pede, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCurto, diaDaSemana, horaDe, SEMANA } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Dia, Id } from '../nucleo/tipos';
  import { altura, diasEntre, dizExagero, limpa, relogio, resumoDaProva, type Nivel, type Passo, type Prova } from './regra';

  /**
   * O que esta rotina teria feito com os dados de verdade da clínica. Cada bolinha é gente: o dia anda para o lado, a
   * hora desce. O período passa uma vez como um filme, e tocar num dia mostra quem.
   */
  interface Props { quando: string; passos: Passo[]; nivel: Nivel; profissional: Id | null; regra?: Id | null; oncontou?: (p: Prova) => void }
  const { quando, passos, nivel, profissional, regra = null, oncontou }: Props = $props();
  let dias = $state<30 | 90>(30);
  let p = $state.raw<Prova | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let vez = 0;
  const corpo = (dia?: Dia): object => ({ quando, passos: limpa(passos), nivel, profissional_id: profissional, regra_id: regra, dias, ...(dia && { dia }) });
  async function busca(): Promise<void> {
    const meu = ++vez;
    indo = true;
    erro = '';
    try {
      const r = await pede<Prova>('POST', '/regras/provar', corpo());
      if (meu !== vez) return;
      const primeira = !p || p.dias !== r.dias;
      p = r;
      dia = null;
      oncontou?.(r);
      if (primeira) passa();
    } catch (e) {
      if (meu === vez) erro = recado(e);
    }
    if (meu === vez) indo = false;
  }
  // O caminho muda a cada toque: a conta espera a mão parar.
  $effect(() => {
    void [quando, JSON.stringify(passos), profissional, dias];
    const t = setTimeout(() => untrack(() => void busca()), untrack(() => p) ? 260 : 0);
    return () => clearTimeout(t);
  });

  /** Até onde o filme já passou, em dias. */
  let visto = $state(0);
  let quadro = 0;
  function passa(): void {
    cancelAnimationFrame(quadro);
    const fim = diasEntre(p!.de, p!.ate).length;
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) return void (visto = fim);
    const ini = performance.now(), dura = 1500;
    const anda = (t: number): void => {
      const x = Math.min(1, (t - ini) / dura);
      visto = fim * (1 - (1 - x) ** 2.2);
      if (x < 1) quadro = requestAnimationFrame(anda);
    };
    visto = 0;
    quadro = requestAnimationFrame(anda);
  }
  $effect(() => () => cancelAnimationFrame(quadro));

  const regua = $derived(p ? diasEntre(p.de, p.ate) : []);
  const coluna = $derived(new Map(regua.map((d, i) => [d, i])));
  let largo = $state(600);
  const ALTO = 208;
  /** À esquerda ficam as horas, sem bolinha por cima. */
  const MARGEM = 30;
  const x = (i: number): number => MARGEM + ((i + 0.5) / Math.max(1, regua.length)) * (largo - MARGEM);
  const bolinhas = $derived((p?.pontos ?? []).flatMap((q) => {
    const i = coluna.get(q.dia);
    if (i === undefined) return [];
    const y = 6 + altura(q.min, p!.freios) * (ALTO - 12);
    const r = (n: number): number => Math.min(11, 2 + Math.sqrt(n) * (dias === 30 ? 1.9 : 1.4));
    // O que foi segurado fica logo embaixo do que foi, sem um tapar o outro.
    let pe = y;
    return (['vai', 'tarefa', 'segura'] as const).filter((k) => q[k]).map((k, n) => {
      const raio = r(q[k]);
      pe += n ? raio + 1 : 0;
      const b = { k, i, dia: q.dia, x: x(i), y: pe, r: raio };
      pe += raio + 1;
      return b;
    });
  }));
  const andando = $derived(visto < regua.length);
  const doDia = $derived(new Map(regua.map((d) => [d, { vai: 0, segura: 0 }])));
  const contas = $derived.by(() => {
    const m = new Map(doDia);
    for (const q of p?.pontos ?? []) {
      const a = m.get(q.dia) ?? { vai: 0, segura: 0 };
      m.set(q.dia, { vai: a.vai + q.vai + q.tarefa, segura: a.segura + q.segura });
    }
    return m;
  });

  let dia = $state<Dia | null>(null);
  let casos = $state.raw<Prova['casos'] | null>(null);
  let pedido = 0;
  $effect(() => {
    const d = dia;
    if (!d) return void (casos = null);
    const meu = ++pedido;
    const t = setTimeout(() => {
      pede<Prova>('POST', '/regras/provar', corpo(d)).then((r) => { if (meu === pedido) casos = r.casos; }, (e) => { if (meu === pedido) erro = recado(e); });
    }, 120);
    return () => clearTimeout(t);
  });
  const doPonteiro = (e: PointerEvent & { currentTarget: HTMLElement }): Dia | undefined => {
    const c = e.currentTarget.getBoundingClientRect();
    return regua[Math.max(0, Math.min(regua.length - 1, Math.floor(((e.clientX - c.left - MARGEM) / (c.width - MARGEM)) * regua.length)))];
  };
  function tecla(e: KeyboardEvent): void {
    const i = dia ? coluna.get(dia)! : regua.length;
    const para = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: regua.length - 1, PageUp: i - 7, PageDown: i + 7 }[e.key];
    if (e.key === 'Escape' && dia) {
      e.preventDefault();
      e.stopPropagation();
      dia = null;
    } else if (para !== undefined) {
      e.preventDefault();
      dia = regua[Math.max(0, Math.min(regua.length - 1, para))]!;
    }
  }
  const nomeDia = (d: Dia): string => `${alta(SEMANA[diaDaSemana(d)]!)}, ${diaCurto(d)}`;
  const falado = $derived(dia ? `${nomeDia(dia)}: ${plural(contas.get(dia)?.vai ?? 0, 'vez', 'vezes')}` : 'Nenhum dia escolhido');
  const marcas = $derived(p ? [p.freios.de, 720, p.freios.ate].map((m) => ({ m, y: 6 + altura(m, p!.freios) * (ALTO - 12) })) : []);
  const passoDias = $derived(dias === 30 ? (largo < 440 ? 7 : 3) : largo < 440 ? 21 : 10);
</script>

<section class={['prova', { indo }]} aria-label="O que teria feito no passado">
  <header class="linha larga quebra">
    <h3 class="cresce" aria-live="polite">{p ? resumoDaProva(p, pal.dono, pal.donos) : 'Vendo os dias que já passaram'}</h3>
    <div class="linha periodo" role="group" aria-label="Período">{#each [30, 90] as const as d (d)}<button class="pilula" aria-pressed={dias === d} onclick={() => (dias = d)}>{d} dias</button>{/each}</div>
  </header>
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
  {#if p}
    <div class="desenho" bind:clientWidth={largo}>
      <span class="silencio" style:height="{marcas[0]!.y}px"><small>Silêncio</small></span>
      <span class="silencio pe" style:top="{marcas[2]!.y}px"><small>Silêncio</small></span>
      {#each marcas as m (m.m)}<i class="hora" style:top="{m.y}px"><small>{relogio(m.m)}</small></i>{/each}
      <!-- Um só ponto de foco: as setas andam de dia em dia, e correr o dedo faz o mesmo. -->
      <div class="toca" role="slider" tabindex="0" aria-label="Dia da linha do tempo" aria-valuemin={0} aria-valuemax={regua.length - 1} aria-valuenow={dia ? coluna.get(dia) : regua.length - 1} aria-valuetext={falado} style:height="{ALTO}px"
        onpointerdown={(e) => { const d = doPonteiro(e); dia = d === dia ? null : (d ?? null); }} onpointermove={(e) => { if (e.buttons || e.pointerType === 'touch') dia = doPonteiro(e) ?? dia; }} onkeydown={tecla}>
        <svg width={largo} height={ALTO} aria-hidden="true">
          {#if dia}<rect class="coluna" x={x(coluna.get(dia)!) - Math.max(7, largo / regua.length / 2)} y="0" width={Math.max(14, largo / regua.length)} height={ALTO} rx="5" />{/if}
          {#each bolinhas as b (`${b.k}${b.dia}${b.y}`)}<circle class={[b.k, { nasceu: b.i <= visto, fora: dia !== null && dia !== b.dia }]} cx={b.x} cy={b.y} r={b.r} />{/each}
          {#if andando}<line class="agora" x1={x(visto - 0.5)} x2={x(visto - 0.5)} y1="0" y2={ALTO} />{/if}
        </svg>
      </div>
      <div class="dias" aria-hidden="true">{#each regua as d, i (d)}{#if (regua.length - 1 - i) % passoDias === 0}<small style:left="{x(i)}px">{i === regua.length - 1 ? 'hoje' : diaCurto(d)}</small>{/if}{/each}</div>
    </div>
    <div class="linha quebra legenda">
      {#if p.mensagens || !p.tarefas}<span><i class="vai"></i>Mensagem</span>{/if}{#if p.tarefas}<span><i class="tarefa"></i>Tarefa da equipe</span>{/if}{#if p.segurou + p.esperou}<span><i class="segura"></i>O freio segurou</span>{/if}
      <span class="cresce"></span>
      {#if !andando && p.pontos.length}<button class="bt solto" onclick={passa}>Ver passar de novo</button>{/if}
    </div>

    {#if dia}
      <div class="quem surge">
        <h4>{nomeDia(dia)}</h4>
        {#if !casos}<p class="apoio">Vendo quem foi.</p>
        {:else if !casos.length}<p class="apoio">Neste dia, ninguém.</p>
        {:else}<ol>{#each casos as c, i (i)}<li class={['sobe', c.que]} style:--i={Math.min(i, 8)}><time>{horaDe(c.quando, sessao.fuso)}</time><div class="cresce"><b>{c.nome ?? (c.faz === 'tarefa' ? 'Equipe' : pal.Um)}</b>{#if c.porque}<span class="freio">{c.porque}</span>{:else if c.texto}<span>{c.texto}</span>{/if}</div></li>{/each}</ol>{/if}
      </div>
    {:else}
      {#if p.exageros.length}
        <div class="exageros">
          <h4>{p.quantos_exageros === 1 ? `Seria demais para 1 ${pal.pessoa}` : `Seria demais para ${p.quantos_exageros} ${pal.pessoas}`}</h4>
          <ul>{#each p.exageros.slice(0, 3) as e, i (i)}<li class="sobe" style:--i={i}><span class="fila" aria-hidden="true">{#each e.horas.slice(0, 14) as _, n (n)}<i class={n < e.recebe ? 'vai' : 'segura'}></i>{/each}</span><p>{dizExagero(e)}</p></li>{/each}</ul>
        </div>
      {/if}
      {#if p.fatos.length || p.motivos.length}<ul class="fatos">{#each p.fatos as t (t)}<li>{t}</li>{/each}{#each p.motivos as m (m.texto)}<li>{plural(m.quantos, 'vez', 'vezes')} o freio segurou: {m.texto.toLowerCase()}</li>{/each}</ul>{/if}
      <p class="miudo">{p.pontos.length ? 'Toque num dia para ver quem. ' : ''}São os dados da clínica. Nada foi enviado nem gravado.</p>
    {/if}
  {/if}
</section>

<style>
  .prova {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 14px;
  }
  .indo .desenho {
    opacity: 0.55;
  }
  h3 {
    min-width: 200px;
    font-size: 15px;
    line-height: 1.4;
    text-wrap: balance;
  }
  h4 {
    margin: 0;
    font-size: 13px;
    font-weight: 600;
  }
  .periodo {
    gap: 6px;
  }
  .desenho {
    position: relative;
    padding-bottom: 22px;
    transition: opacity 200ms;
  }
  .silencio {
    position: absolute;
    inset: 0 0 auto;
    border-radius: 6px;
    background: var(--bandeja);
  }
  .silencio.pe {
    inset: auto 0 22px;
  }
  .silencio small {
    position: absolute;
    right: 8px;
    top: 50%;
    translate: 0 -50%;
    color: var(--tinta-3);
    font-size: 11.5px;
  }
  .hora {
    position: absolute;
    inset-inline: 0;
    border-top: 1px dashed var(--linha-forte);
  }
  .hora small {
    position: absolute;
    left: 0;
    top: 2px;
    padding-inline: 2px 4px;
    background: var(--papel);
    border-radius: 4px;
    color: var(--tinta-3);
    font-size: 11.5px;
    font-style: normal;
  }
  .toca {
    position: relative;
    border-radius: 6px;
    cursor: pointer;
    touch-action: pan-y;
  }
  svg {
    overflow: visible;
  }
  circle {
    transform-box: fill-box;
    transform-origin: center;
    scale: 0;
    transition: scale 260ms var(--curva), opacity 180ms;
  }
  circle.nasceu {
    scale: 1;
  }
  circle.fora {
    opacity: 0.28;
  }
  circle.vai {
    fill: var(--cor);
    stroke: var(--papel);
    stroke-width: 1;
  }
  circle.tarefa {
    fill: var(--tinta-2);
    stroke: var(--papel);
    stroke-width: 1;
  }
  circle.segura {
    fill: var(--papel);
    stroke: var(--atencao);
    stroke-width: 1.6;
  }
  .coluna {
    fill: var(--suave);
  }
  .agora {
    stroke: var(--cor);
    stroke-width: 2;
  }
  .dias {
    position: absolute;
    inset: auto 0 0;
    height: 18px;
  }
  .dias small {
    position: absolute;
    translate: -50% 0;
    color: var(--tinta-3);
    font-size: 11.5px;
    white-space: nowrap;
  }
  .dias small:last-child {
    translate: -80% 0;
  }
  .legenda {
    gap: 6px 14px;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .legenda span:not(.cresce) {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .legenda i,
  .fila i {
    width: 9px;
    height: 9px;
    border-radius: 50%;
  }
  i.vai {
    background: var(--cor);
  }
  i.tarefa {
    background: var(--tinta-2);
  }
  i.segura {
    border: 1.6px solid var(--atencao);
  }
  .exageros {
    display: grid;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  .exageros h4 {
    color: var(--atencao);
  }
  .exageros li + li {
    margin-top: 10px;
  }
  .exageros p {
    margin-top: 4px;
    font-size: 13px;
  }
  .fila {
    display: flex;
    gap: 5px;
  }
  .fatos {
    display: grid;
    gap: 6px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .quem {
    display: grid;
    gap: 8px;
  }
  ol {
    max-height: 300px;
    overflow: auto;
  }
  ol li {
    display: flex;
    gap: 12px;
    padding: 9px 0;
    border-bottom: 1px solid var(--linha);
  }
  time {
    flex: none;
    color: var(--tinta-2);
    font-size: 13px;
  }
  li b {
    display: block;
    font-weight: 600;
  }
  li span:not(.fila) {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  li .freio.freio {
    color: var(--atencao);
  }
</style>
