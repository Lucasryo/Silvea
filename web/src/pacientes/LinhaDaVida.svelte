<script lang="ts">
  import { pasta } from '../agenda/pasta';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio } from '../nucleo/tempo';
  import type { Dia } from '../nucleo/tipos';
  import { faz } from './diz';
  import { porDia, regua, type Evento } from './historia';

  /**
   * A linha do dia, só que da vida toda da pessoa na clínica: um traço por coisa, na cor de quem fez, e o âmbar no hoje.
   * Vê-se de longe quem vem sempre, quem sumiu e quando. Tocar leva até lá.
   */
  const { eventos, onvai }: { eventos: Evento[]; onvai: (d: Dia) => void } = $props();
  const r = $derived(regua(eventos, sessao.hoje));
  const dias = $derived(porDia(eventos));
  let caixa: HTMLElement;
  let sobre = $state<Dia | null>(null);
  const oDia = $derived(sobre ? dias.find((d) => d.dia === sobre) : undefined);
  function perto(e: PointerEvent | MouseEvent): Dia | null {
    const b = caixa.getBoundingClientRect();
    const x = ((e.clientX - b.x) / b.width) * 100;
    let m: Dia | null = null;
    for (const d of dias) if (!m || Math.abs(r.em(d.dia) - x) < Math.abs(r.em(m) - x)) m = d.dia;
    return m;
  }
</script>

<!-- A mesma história está escrita logo abaixo: aqui é só o desenho dela. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div bind:this={caixa} class="vida" aria-hidden="true" onpointermove={(e) => e.pointerType !== 'touch' && (sobre = perto(e))} onpointerleave={() => (sobre = null)} onclick={(e) => { const d = perto(e); if (d) onvai(d); }}>
  {#each r.anos as a (a.a)}<span class="ano" style:left="{a.x}%">{a.a}</span>{/each}
  {#each dias as d (d.dia)}
    {#each d.itens.slice(0, 5) as e, i (e.chave)}<i class={{ vez: d.dia === sobre, adiante: d.dia > sessao.hoje }} style:left="{r.em(d.dia)}%" style:bottom="{5 + i * 5}px" style:background={pasta(e.prof)}></i>{/each}
  {/each}
  <span class="nivel" style:width="{r.em(sessao.hoje)}%"></span>
  <b style:left="{r.em(sessao.hoje)}%">hoje</b>
  {#if oDia}<span class="conta" style:left="clamp(90px, {r.em(oDia.dia)}%, calc(100% - 90px))"><strong>{diaCheio(oDia.dia)}</strong>{oDia.dia > sessao.hoje ? 'marcado' : faz(oDia.dia, sessao.hoje)}<small>{oDia.itens.slice(0, 3).map((e) => e.titulo).join(', ')}{oDia.itens.length > 3 ? ` e mais ${oDia.itens.length - 3}` : ''}</small></span>{/if}
</div>

<style>
  .vida {
    position: relative;
    height: 48px;
    border-bottom: 1px solid var(--linha);
    cursor: pointer;
    touch-action: pan-y;
  }
  .ano {
    position: absolute;
    top: 0;
    bottom: 0;
    padding-left: 6px;
    border-left: 1px solid var(--linha);
    color: var(--tinta-3);
    font-size: 11.5px;
    line-height: 14px;
  }
  .ano:first-child {
    border-color: transparent;
    padding-left: 0;
  }
  i {
    position: absolute;
    width: 9px;
    height: 3px;
    margin-left: -4.5px;
    border-radius: 2px;
    transition: transform 180ms var(--curva), left 420ms var(--curva);
    animation: surge 300ms ease-out;
  }
  i.vez {
    transform: scaleX(1.7);
  }
  .adiante {
    opacity: 0.45;
  }
  .nivel {
    position: absolute;
    left: 0;
    bottom: -1px;
    height: 2px;
    background: var(--ambar);
  }
  b {
    position: absolute;
    bottom: 0;
    padding: 0 5px;
    border-radius: 4px 4px 0 0;
    background: var(--ambar);
    font-size: 11px;
    font-weight: 650;
    line-height: 15px;
    translate: -50% 0;
  }
  .conta {
    position: absolute;
    top: calc(100% + 6px);
    z-index: 4;
    width: 180px;
    padding: 8px 11px;
    border-radius: var(--r);
    background: var(--tinta);
    color: #fff;
    font-size: 12.5px;
    line-height: 1.4;
    translate: -50% 0;
    pointer-events: none;
    animation: surge 120ms;
  }
  .conta strong {
    margin-right: 7px;
    font-weight: 600;
  }
  .conta small {
    display: block;
    font-size: 12px;
    opacity: 0.75;
  }
</style>
