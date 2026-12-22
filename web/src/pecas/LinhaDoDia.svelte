<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { regua } from '../agenda/grade';
  import { pasta } from '../agenda/pasta';
  import { passos } from '../desfazer/passos.svelte';
  import type { PassoNaLista } from '../desfazer/regra';
  import { le } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaDaSemana, hora, horaDe, instante, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Compromisso } from '../nucleo/tipos';

  /**
   * O dia inteiro correndo no pé do cabeçalho, em qualquer tela: o âmbar que anda com o relógio.
   * É a assinatura do sistema. Passar o mouse acende um traço por horário. Puxar o âmbar para trás conta o que a pessoa
   * já fez, hora por hora, e soltar abre a história dali para voltar o que precisar.
   */
  const hoje = $derived(agenda.doDia(sessao.hoje));
  const min = (iso: string): number => partes(iso, sessao.fuso).min;
  const faixa = $derived.by(() => {
    const s = diaDaSemana(sessao.hoje);
    return regua([
      ...agenda.profissionais.flatMap((p) => p.expediente.filter((e) => e.dia === s).map((e) => ({ de: e.de_min, ate: e.ate_min }))),
      ...hoje.map((c) => ({ de: min(c.inicio), ate: min(c.fim) })),
    ]);
  });
  const em = (m: number): number => Math.max(0, Math.min(100, ((m - faixa.de) / (faixa.ate - faixa.de)) * 100));
  const equipe = $derived(agenda.profissionais.filter((p) => hoje.some((c) => c.profissional_id === p.id)));
  const feitos = $derived(hoje.filter((c) => c.situacao === 'finalizado').length);
  const agora = $derived(em(sessao.minuto));

  let caixa = $state<HTMLElement>();
  let sobre = $state<{ x: number; m: number; quem: Compromisso[] } | null>(null);

  /** O minuto até onde a pessoa puxou o tempo. Nulo é o relógio andando sozinho. */
  let puxa = $state<number | null>(null);
  let feitosPorMim = $state.raw<PassoNaLista[]>([]);
  const depois = $derived(puxa === null ? [] : feitosPorMim.filter((p) => partes(p.quando, sessao.fuso).dia === sessao.hoje && min(p.quando) >= puxa!));
  let andou = $state(false);
  function segura(e: PointerEvent): void {
    if (e.button) return;
    e.stopPropagation();
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
    andou = false;
    sobre = null;
    puxa = sessao.minuto;
    le<{ itens: PassoNaLista[] }>('/passos?meus=true').then((r) => (feitosPorMim = r.itens), () => {});
  }
  function arrasta(e: PointerEvent): void {
    if (puxa === null || !caixa) return;
    e.stopPropagation();
    const r = caixa.getBoundingClientRect();
    const m = Math.round(faixa.de + ((e.clientX - r.x) / r.width) * (faixa.ate - faixa.de));
    if (Math.abs(m - sessao.minuto) > 3) andou = true;
    puxa = Math.max(faixa.de, Math.min(sessao.minuto, m));
  }
  function solta(e: PointerEvent): void {
    if (puxa === null) return;
    const de = { x: e.clientX, y: e.clientY, w: 0, h: 0 };
    if (andou) passos.historia = { corte: Date.parse(instante(sessao.hoje, puxa, sessao.fuso)), de };
    puxa = null;
  }

  function passa(e: PointerEvent): void {
    if (puxa !== null) return;
    if (!caixa || e.pointerType === 'touch') return;
    const r = caixa.getBoundingClientRect();
    const m = faixa.de + ((e.clientX - r.x) / r.width) * (faixa.ate - faixa.de);
    sobre = { x: Math.max(110, Math.min(r.width - 110, e.clientX - r.x)), m, quem: hoje.filter((c) => min(c.inicio) <= m && min(c.fim) > m) };
  }
</script>

{#if agenda.pronta && hoje.length}
  <button
    bind:this={caixa}
    class="dia"
    aria-label="O dia de hoje: {feitos} de {plural(hoje.length, 'horário feito', 'horários feitos')}. Abrir a agenda"
    onpointermove={passa}
    onpointerleave={() => (sobre = null)}
    onclick={() => (andou ? (andou = false) : rota.vai('/agenda'))}
  >
    {#each hoje as c (c.id)}
      {const fila = $derived(equipe.findIndex((p) => p.id === c.profissional_id))}
      <i
        class={c.situacao}
        style:left="{em(min(c.inicio))}%"
        style:width="calc({em(min(c.fim)) - em(min(c.inicio))}% - 2px)"
        style:bottom="{4 + (fila % 4) * 4}px"
      ></i>
    {/each}
    <span class={['nivel', { solto: puxa !== null }]} style:--n={(puxa === null ? agora : em(puxa)) / 100}></span>
    {#if agora > 1}
      <!-- O teclado e o leitor de tela chegam ao mesmo lugar pelo botão Voltar no tempo, no cabeçalho. -->
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <span class={['agora', { solto: puxa !== null }]} style:left="min(100% - 30px, {puxa === null ? agora : em(puxa)}%)" onpointerdown={segura} onpointermove={arrasta} onpointerup={solta} onpointercancel={() => (puxa = null)}>{hora(puxa ?? sessao.minuto)}</span>
    {/if}
    {#if puxa !== null && caixa}
      <span class="conta tempo" style:left="{Math.max(130, Math.min(caixa.offsetWidth - 130, (em(puxa) / 100) * caixa.offsetWidth))}px">
        <b>{depois.length ? `${plural(depois.length, 'passo seu', 'passos seus')} depois das ${hora(puxa)}` : puxa < sessao.minuto ? `Nada seu depois das ${hora(puxa)}` : 'Puxe para trás'}</b>
        {#each depois.slice(-3).reverse() as p (p.id)}<span class={{ riscado: p.desfeito }}><em>{p.titulo}</em><small>{horaDe(p.quando, sessao.fuso)}</small></span>{/each}
        {#if andou}<small>Solte para ver e desfazer</small>{/if}
      </span>
    {/if}
    {#if sobre}
      <span class="conta" style:left="{sobre.x}px">
        <b>{hora(Math.round(sobre.m / 5) * 5)}</b>
        {#each sobre.quem.slice(0, 4) as c (c.id)}<span><u style:background={pasta(c.profissional_id)}></u>{c.paciente.nome}<small>{horaDe(c.inicio, sessao.fuso)}</small></span>{:else}<small>Ninguém marcado</small>{/each}
      </span>
    {/if}
  </button>
{/if}

<style>
  .dia {
    position: absolute;
    inset: auto 0 -1px;
    height: var(--alvo);
    cursor: pointer;
  }
  i {
    position: absolute;
    height: 2.5px;
    border-radius: 2px;
    background: #b9babd;
    opacity: 0;
    transition: opacity 240ms;
  }
  .dia:is(:hover, :focus-visible) i {
    opacity: 1;
  }
  .chegou,
  .atendimento {
    background: var(--cor);
  }
  .nivel {
    position: absolute;
    inset: auto 0 0;
    height: 2px;
    background: var(--ambar);
    transform: scaleX(var(--n));
    transform-origin: left;
    transition: transform 900ms var(--curva);
    animation: enche 900ms var(--curva);
  }
  @keyframes enche {
    from {
      transform: scaleX(0);
    }
  }
  .agora {
    position: absolute;
    bottom: 0;
    padding: 0 5px;
    border-radius: 4px 4px 0 0;
    background: var(--ambar);
    color: var(--sobre-cor);
    font-size: 11px;
    font-weight: 650;
    line-height: 15px;
    translate: -50% 0;
    transition: left 900ms var(--curva);
    cursor: grab;
    touch-action: none;
  }
  .agora::after {
    content: '';
    position: absolute;
    inset: -8px -10px 0;
  }
  .solto {
    transition: none;
    cursor: grabbing;
  }
  .tempo {
    width: 252px;
  }
  .tempo em {
    overflow: hidden;
    font-style: normal;
    text-overflow: ellipsis;
  }
  .tempo .riscado em {
    opacity: 0.6;
    text-decoration: line-through;
  }
  .conta {
    position: absolute;
    top: calc(100% + 8px);
    z-index: 30;
    display: grid;
    gap: 3px;
    width: 212px;
    padding: 9px 11px;
    border-radius: var(--r);
    background: var(--tinta);
    color: #fff;
    font-size: 12.5px;
    line-height: 1.35;
    text-align: left;
    translate: -50% 0;
    pointer-events: none;
    animation: surge 120ms;
  }
  .conta span {
    display: flex;
    align-items: center;
    gap: 7px;
    white-space: nowrap;
  }
  u {
    width: 3px;
    height: 12px;
    flex: none;
    border-radius: 2px;
  }
  small {
    color: #c3c4c7;
    font-size: 12px;
  }
  .conta span small {
    margin-left: auto;
  }
  @media (max-width: 900px) {
    .agora {
      display: none;
    }
  }
</style>
