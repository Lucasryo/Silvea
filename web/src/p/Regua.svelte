<script lang="ts">
  /** De 0 a 10, com o dedo ou com as setas. O dedo pode escorregar pela régua até soltar. */
  const { valor, nomeada, pontas, onmuda }: { valor: number | null; nomeada: string; pontas?: [string, string] | undefined; onmuda: (n: number) => void } = $props();
  let caixa: HTMLDivElement | undefined = $state();
  function anda(e: KeyboardEvent): void {
    const d = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1 }[e.key];
    if (!d) return;
    e.preventDefault();
    const n = Math.max(0, Math.min(10, (valor ?? 5) + d));
    onmuda(n);
    caixa?.querySelectorAll<HTMLElement>('button')[n]?.focus();
  }
  function escorrega(e: PointerEvent): void {
    if (!e.buttons) return;
    const b = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>('[data-n]');
    if (b && caixa?.contains(b) && Number(b.dataset.n) !== valor) {
      onmuda(Number(b.dataset.n));
      navigator.vibrate?.(8);
    }
  }
</script>

<div>
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div bind:this={caixa} class="notas" role="radiogroup" aria-labelledby={nomeada} onkeydown={anda} onpointermove={escorrega}>{#each { length: 11 }, n (n)}<button type="button" class="op" data-n={n} role="radio" aria-checked={valor === n} tabindex={(valor ?? 0) === n ? 0 : -1} onclick={() => onmuda(n)}>{n}</button>{/each}</div>
  {#if pontas}<p class="pontas apoio"><span>{pontas[0]}</span><span>{pontas[1]}</span></p>{/if}
</div>

<style>
  .notas {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 8px;
    touch-action: pan-y;
  }
  .notas .op {
    justify-content: center;
    padding: 0;
    min-height: 44px;
    font-size: 1.15em;
  }
  .notas .op:last-child {
    grid-column: span 2;
  }
  .pontas {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 2px 12px;
    margin-top: 10px;
  }
</style>
