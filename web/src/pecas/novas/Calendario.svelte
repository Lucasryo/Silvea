<script lang="ts">
  import { untrack } from 'svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { alta, diaDaSemana, diaLongo, MESES, somaDias } from '../../nucleo/tempo';
  import type { Dia } from '../../nucleo/tipos';
  import Icone from '../Icone.svelte';
  /** O mês em quadradinhos, no mouse e no teclado. Dia fora de `min` e `max` fica apagado. */
  const { dia, min, max, onescolhe, foca = false }: { dia: Dia | null; min?: Dia | undefined; max?: Dia | undefined; onescolhe: (d: Dia) => void; foca?: boolean } = $props();
  let vez = $state<Dia>(untrack(() => dia ?? sessao.hoje));
  const mes = $derived(vez.slice(0, 7));
  const dias = $derived.by(() => {
    const um = `${mes}-01`;
    const ini = somaDias(um, -((diaDaSemana(um) + 6) % 7));
    const v = Array.from({ length: 42 }, (_, i) => somaDias(ini, i));
    return v[35]!.startsWith(mes) ? v : v.slice(0, 35);
  });
  const fora = (d: Dia): boolean => Boolean((min && d < min) || (max && d > max));
  function pula(n: number): void {
    const [a, m] = mes.split('-').map(Number) as [number, number];
    const t = a * 12 + m - 1 + n;
    vez = `${Math.floor(t / 12)}-${String((t % 12) + 1).padStart(2, '0')}-01`;
  }
  let caixa: HTMLDivElement;
  function tecla(e: KeyboardEvent): void {
    const n = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 }[e.key];
    if (!n && e.key !== 'PageUp' && e.key !== 'PageDown') return;
    e.preventDefault();
    if (n) vez = somaDias(vez, n);
    else pula(e.key === 'PageUp' ? -1 : 1);
    requestAnimationFrame(() => caixa.querySelector<HTMLElement>('[tabindex="0"]')?.focus());
  }
</script>

<div class="cal">
  <div class="alto"><button type="button" class="bt solto so" aria-label="Mês anterior" disabled={Boolean(min) && `${mes}-01` <= min!} onclick={() => pula(-1)}><Icone nome="esq" t={18} /></button><b aria-live="polite">{alta(MESES[+mes.slice(5) - 1]!)} de {mes.slice(0, 4)}</b><button type="button" class="bt solto so" aria-label="Mês seguinte" disabled={Boolean(max) && somaDias(`${mes}-28`, 4) > max!} onclick={() => pula(1)}><Icone nome="dir" t={18} /></button></div>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div class="mes" role="group" aria-label="Dias do mês" bind:this={caixa} onkeydown={tecla}>
    {#each ['S', 'T', 'Q', 'Q', 'S', 'S', 'D'] as d, i (i)}<span aria-hidden="true">{d}</span>{/each}
    {#each dias as d (d)}<button type="button" class={{ outro: !d.startsWith(mes), hoje: d === sessao.hoje, sim: d === dia }} disabled={fora(d)} tabindex={d === vez ? 0 : -1} data-foco={(foca && d === vez) || undefined} aria-label={diaLongo(d)} aria-pressed={d === dia} aria-current={d === sessao.hoje ? 'date' : undefined} onclick={() => onescolhe(d)}>{Number(d.slice(8))}</button>{/each}
  </div>
</div>

<style>
  .alto {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 4px;
  }
  b {
    font-weight: 600;
  }
  .mes {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 2px;
    text-align: center;
  }
  span {
    padding: 4px 0;
    color: var(--tinta-3);
    font-size: 12px;
  }
  .mes button {
    height: var(--alvo);
    border-radius: var(--r);
    font-weight: 500;
    text-align: center;
  }
  .mes button:hover:not(:disabled, .sim) {
    background: var(--nevoa);
  }
  .outro,
  .mes button:disabled {
    color: var(--tinta-3);
  }
  .mes button:disabled {
    opacity: 0.45;
  }
  .hoje {
    box-shadow: inset 0 0 0 1.5px var(--ambar);
  }
  .mes .sim {
    background: var(--cor);
    color: #fff;
    font-weight: 600;
  }
</style>
