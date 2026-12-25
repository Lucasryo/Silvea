<script lang="ts">
  import { parado } from '../../../corpo/placa';
  import type { Parada } from './paradas';

  /** O tempo na mão: arrastar passa o corpo de uma consulta à outra; soltar encosta na mais perto. */
  interface Props { paradas: Parada[]; valor: number; contra: number; fala: string; onmuda: (v: number) => void }
  const { paradas, valor, contra, fala, onmuda }: Props = $props();
  const fim = $derived(paradas.length - 1);
  const perto = $derived(Math.round(valor));
  const x = (i: number): string => `${(i / fim) * 100}%`;
  let raf = 0;
  /** Anda até lá passando por todas as que estão no caminho. */
  export function vai(i: number): void {
    cancelAnimationFrame(raf);
    if (parado()) return onmuda(i);
    const [de, t0, dura] = [valor, performance.now(), 240 + 200 * Math.abs(i - valor)];
    const passo = (): void => {
      const u = Math.min(1, (performance.now() - t0) / dura);
      onmuda(u < 1 ? de + (i - de) * (1 - (1 - u) ** 3) : i);
      if (u < 1) raf = requestAnimationFrame(passo);
    };
    passo();
  }
  function tecla(e: KeyboardEvent): void {
    const i = { ArrowLeft: perto - 1, ArrowDown: perto - 1, ArrowRight: perto + 1, ArrowUp: perto + 1, Home: 0, End: fim }[e.key];
    if (i === undefined) return;
    e.preventDefault();
    vai(Math.max(0, Math.min(fim, i)));
  }
  $effect(() => () => cancelAnimationFrame(raf));
</script>

<div class="tempo">
  <div class="trilho">
    <span class="linha" aria-hidden="true"></span>
    <span class="feito" aria-hidden="true" style:left={x(Math.max(0, Math.min(valor, contra)))} style:width={contra < 0 ? 0 : x(Math.abs(valor - contra))}></span>
    {#each paradas as p, i (p.id)}<i aria-hidden="true" class={{ contra: i === contra, meta: p.tipo === 'meta' }} style:left={x(i)}></i>{/each}
    <input type="range" aria-label="Consulta que o corpo mostra" aria-valuetext={fala} min="0" max={fim} step="0.01" value={valor} oninput={(e) => { cancelAnimationFrame(raf); onmuda(Number(e.currentTarget.value)); }} onchange={() => vai(perto)} onkeydown={tecla} />
  </div>
  <div class="nomes">
    {#each paradas as p, i (p.id)}<button type="button" tabindex="-1" class={{ sim: i === perto, some: paradas.length > 5 && i !== perto && i !== 0 && p.tipo === 'antes' && (i % 2 === 1 || i === perto - 1) }} style:left={x(i)} aria-label="Ver {p.nome}" onclick={() => vai(i)}>{p.curto}</button>{/each}
  </div>
</div>

<style>
  .tempo {
    padding: 0 30px;
  }
  .trilho {
    position: relative;
    height: var(--alvo);
  }
  .linha,
  .feito {
    position: absolute;
    top: 50%;
    left: 0;
    right: 0;
    height: 2px;
    margin-top: -1px;
    border-radius: 1px;
    background: var(--linha-forte);
  }
  .feito {
    right: auto;
    background: var(--cor);
  }
  i {
    position: absolute;
    top: 50%;
    width: 9px;
    height: 9px;
    margin: -4.5px;
    border: 2px solid var(--papel);
    border-radius: 50%;
    background: var(--tinta-3);
  }
  i.meta {
    border-color: var(--tinta-3);
    background: var(--papel);
  }
  i.contra {
    background: var(--tinta);
  }
  input {
    position: absolute;
    inset: 0 -11px;
    width: calc(100% + 22px);
    height: 100%;
    margin: 0;
    background: none;
    appearance: none;
    cursor: grab;
    touch-action: pan-y;
  }
  input:active {
    cursor: grabbing;
  }
  input:focus-visible {
    outline: none;
  }
  input::-webkit-slider-thumb {
    width: 22px;
    height: 22px;
    border: 3px solid var(--papel);
    border-radius: 50%;
    background: var(--cor);
    box-shadow: var(--sombra);
    appearance: none;
  }
  input::-moz-range-thumb {
    width: 16px;
    height: 16px;
    border: 3px solid var(--papel);
    border-radius: 50%;
    background: var(--cor);
    box-shadow: var(--sombra);
  }
  input:focus-visible::-webkit-slider-thumb {
    outline: 2px solid var(--tinta);
    outline-offset: 1px;
  }
  input:focus-visible::-moz-range-thumb {
    outline: 2px solid var(--tinta);
    outline-offset: 1px;
  }
  .nomes {
    position: relative;
    height: 26px;
    margin-top: -6px;
  }
  button {
    position: absolute;
    top: 0;
    min-width: var(--alvo);
    height: 26px;
    transform: translateX(-50%);
    color: var(--tinta-3);
    font-size: 12.5px;
    text-align: center;
    white-space: nowrap;
  }
  .sim {
    color: var(--tinta);
    font-weight: 600;
  }
  .some {
    opacity: 0;
    pointer-events: none;
  }
  @media (pointer: coarse) {
    .nomes,
    button {
      height: 44px;
    }
  }
</style>
