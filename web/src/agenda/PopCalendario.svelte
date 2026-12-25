<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaDaSemana, diaLongo, MESES, somaDias } from '../nucleo/tempo';
  import type { Dia } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';

  const { dia, de, onfecha, onescolhe }: { dia: Dia; de: Origem; onfecha: () => void; onescolhe: (d: Dia) => void } = $props();
  // svelte-ignore state_referenced_locally
  let foco = $state(dia);
  const mes = $derived(foco.slice(0, 7));
  const dias = $derived.by(() => {
    const um = `${mes}-01`;
    const ini = somaDias(um, -((diaDaSemana(um) + 6) % 7));
    return Array.from({ length: 42 }, (_, i) => somaDias(ini, i));
  });
  function pula(n: number): void {
    const [a, m] = mes.split('-').map(Number) as [number, number];
    const t = a * 12 + m - 1 + n;
    foco = `${Math.floor(t / 12)}-${String((t % 12) + 1).padStart(2, '0')}-01`;
  }
  let caixa: HTMLDivElement;
  function tecla(e: KeyboardEvent): void {
    const n = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 }[e.key];
    if (!n) return;
    e.preventDefault();
    foco = somaDias(foco, n);
    requestAnimationFrame(() => caixa.querySelector<HTMLElement>('[tabindex="0"]')?.focus());
  }
</script>

<Pop titulo="{alta(MESES[+mes.slice(5) - 1]!)} de {mes.slice(0, 4)}" {de} largura={372} {onfecha}>
  {#snippet children(fecha)}
    <div class="linha larga">
      <button class="bt so" aria-label="Mês anterior" onclick={() => pula(-1)}><Icone nome="esq" /></button>
      <button class="bt solto" onclick={() => { onescolhe(sessao.hoje); fecha(); }}>Ir para hoje</button>
      <button class="bt so" aria-label="Próximo mês" onclick={() => pula(1)}><Icone nome="dir" /></button>
    </div>
    <!-- svelte-ignore a11y_interactive_supports_focus -->
    <div class="mes" role="grid" aria-label="Dias do mês" bind:this={caixa} onkeydown={tecla}>
      {#each ['seg', 'ter', 'qua', 'qui', 'sex', 'sáb', 'dom'] as d (d)}<span class="miudo" aria-hidden="true">{d}</span>{/each}
      {#each dias as d (d)}
        <button class={{ fora: !d.startsWith(mes), hoje: d === sessao.hoje, sim: d === dia }} tabindex={d === foco ? 0 : -1} data-foco={d === dia || undefined} aria-label={diaLongo(d)} aria-current={d === sessao.hoje ? 'date' : undefined} onclick={() => { onescolhe(d); fecha(); }}>{Number(d.slice(8))}</button>
      {/each}
    </div>
  {/snippet}
</Pop>

<style>
  .mes {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 2px;
    margin-top: 12px;
    text-align: center;
  }
  .mes span {
    padding: 4px 0;
  }
  .mes button {
    height: var(--alvo);
    border-radius: var(--r);
    font-weight: 500;
    text-align: center;
  }
  .mes button:hover {
    background: var(--nevoa);
  }
  .fora {
    color: var(--tinta-3);
  }
  .hoje {
    color: var(--link);
    font-weight: 700 !important;
    box-shadow: inset 0 0 0 1px var(--cor);
  }
  .mes .sim {
    background: var(--tinta);
    color: var(--papel);
    box-shadow: none;
  }
</style>
