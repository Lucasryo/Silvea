<script lang="ts">
  import { hora } from '../nucleo/tempo';
  import { dia } from './dia.svelte';
  import { DIA, EQUIPE } from './regra';

  /** A linha do dia, a mesma que corre no alto do sistema. Aqui ela é a rolagem: anda com a página, e puxar o âmbar leva a página. */
  const { onleva, onpula }: { onleva: (min: number) => void; onpula: (d: 1 | -1) => void } = $props();
  let caixa: HTMLDivElement;
  let puxando = $state(false);
  const em = (m: number): number => ((m - DIA.de) / (DIA.ate - DIA.de)) * 100;
  const HORAS = [8, 10, 12, 14, 16, 18];
  const agora = $derived(Math.max(0, Math.min(100, em(dia.minuto))));
  function leva(e: PointerEvent): void {
    const r = caixa.getBoundingClientRect();
    onleva(DIA.de + Math.max(0, Math.min(1, (e.clientX - r.x) / r.width)) * (DIA.ate - DIA.de));
  }
  function pega(e: PointerEvent): void {
    if (e.button) return;
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
    puxando = true;
    leva(e);
  }
  function tecla(e: KeyboardEvent): void {
    const d = e.key === 'ArrowRight' || e.key === 'ArrowUp' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowDown' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    onpula(d);
  }
</script>

<div
  bind:this={caixa}
  class={['linha-do-dia', { puxando }]}
  role="slider"
  tabindex="0"
  aria-label="Hora do dia. Setas andam de uma parte para outra"
  aria-valuemin={DIA.de}
  aria-valuemax={DIA.ate}
  aria-valuenow={Math.round(dia.minuto)}
  aria-valuetext={hora(Math.floor(dia.minuto))}
  onpointerdown={pega}
  onpointermove={(e) => puxando && leva(e)}
  onpointerup={() => (puxando = false)}
  onpointercancel={() => (puxando = false)}
  onkeydown={tecla}
>
  {#each HORAS as h (h)}<small style:left="{em(h * 60)}%">{h}h</small>{/each}
  {#each dia.horarios as c (c.id)}
    {const q = $derived(EQUIPE.findIndex((x) => x.id === c.prof))}
    <i class={{ foi: c.de + c.dura <= dia.minuto, vez: c.de <= dia.minuto && c.de + c.dura > dia.minuto }} style:left="{em(c.de)}%" style:width="calc({em(c.de + c.dura) - em(c.de)}% - 2px)" style:top="{18 + q * 6}px" style:--p={EQUIPE[q]!.cor}></i>
  {/each}
  <span class="nivel" style:transform="scaleX({agora / 100})"></span>
  <b style:left="clamp(24px, {agora}%, 100% - 24px)">{hora(Math.floor(dia.minuto))}</b>
</div>

<style>
  .linha-do-dia {
    position: relative;
    height: 42px;
    margin: 0 24px;
    cursor: grab;
    touch-action: pan-y;
    user-select: none;
    -webkit-user-select: none;
  }
  .puxando {
    cursor: grabbing;
  }
  small {
    position: absolute;
    top: 0;
    color: var(--tinta-3);
    font-size: 11px;
    line-height: 14px;
    translate: -50% 0;
  }
  i {
    position: absolute;
    height: 3px;
    border-radius: 2px;
    background: var(--p);
    transition: left 420ms var(--curva), top 420ms var(--curva), opacity 400ms;
  }
  .foi {
    opacity: 0.28;
  }
  .nivel {
    position: absolute;
    inset: auto 0 0;
    height: 2px;
    background: var(--ambar);
    transform-origin: left;
  }
  b {
    position: absolute;
    bottom: 0;
    padding: 0 7px;
    border-radius: 5px 5px 0 0;
    background: var(--ambar);
    font-size: 12.5px;
    font-weight: 650;
    line-height: 19px;
    translate: -50% 0;
  }
  @media (max-width: 760px) {
    .linha-do-dia {
      margin: 0 16px;
    }
  }
</style>
