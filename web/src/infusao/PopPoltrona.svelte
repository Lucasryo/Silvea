<script lang="ts">
  import { onMount } from 'svelte';
  import { le, recado } from '../nucleo/api';
  import { primeiro } from '../nucleo/texto';
  import type { NaSala } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';

  const { atual, nome, de, onfecha, onescolhe }: { atual: number | null; nome: string; de: Origem; onfecha: () => void; onescolhe: (n: number | null) => Promise<void> } = $props();
  let quem = $state.raw(new Map<number, string>());
  let erro = $state('');
  let indo = $state(false);
  const busca = (): Promise<void> => le<{ itens: NaSala[] }>('/infusoes/sala').then((l) => void (quem = new Map(l.itens.flatMap((x) => (x.poltrona ? [[x.poltrona, x.paciente.nome] as const] : [])))));
  onMount(() => void busca().catch(() => {}));
  // A clínica não diz quantas tem: mostra uma dúzia, ou uma fileira além da maior em uso.
  const quantas = $derived(Math.min(200, Math.max(12, Math.ceil((Math.max(0, atual ?? 0, ...quem.keys()) + 1) / 4) * 4)));
  async function vai(n: number | null, fecha: () => void): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      await onescolhe(n);
      fecha();
    } catch (e) {
      erro = recado(e);
      void busca().catch(() => {});
    }
    indo = false;
  }
</script>

<Pop titulo="Qual poltrona?" sub="Para {nome}" {de} largura={360} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <div class="grade">
        {#each Array.from({ length: quantas }, (_, i) => i + 1) as n (n)}
          {const ocupa = $derived(n === atual ? undefined : quem.get(n))}
          <button class={['sobe', { on: n === atual }]} style:--i={n / 2} disabled={Boolean(ocupa) || indo} aria-pressed={n === atual} aria-label="Poltrona {n}{ocupa ? `, com ${ocupa}` : ''}" onclick={() => vai(n, fecha)}><b>{n}</b><small class="corta">{ocupa ? primeiro(ocupa) : n === atual ? 'aqui' : 'livre'}</small></button>
        {/each}
      </div>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if atual}<button class="bt todo" onclick={() => vai(null, fecha)}>Deixar sem poltrona</button>{/if}
    </div>
  {/snippet}
</Pop>

<style>
  .grade {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
  }
  .grade button {
    display: grid;
    justify-items: center;
    min-width: 0;
    min-height: 50px;
    align-content: center;
    padding: 4px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
  }
  .grade button:not(:disabled):hover {
    background: var(--nevoa);
  }
  .grade button:disabled {
    border-color: transparent;
    background: var(--nevoa);
  }
  .on {
    border-color: var(--cor) !important;
    background: var(--suave);
    color: var(--link);
  }
  b {
    font-size: 15px;
    font-weight: 600;
  }
  small {
    max-width: 100%;
    font-size: 12px;
    color: var(--tinta-2);
  }
</style>
