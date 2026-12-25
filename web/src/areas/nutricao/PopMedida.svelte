<script lang="ts">
  import type { Origem } from '../../pecas/lugar';
  import Pop from '../../pecas/Pop.svelte';
  import { leNumero } from '../numero';
  import { emGramas, leQuanto } from './regra';
  import type { Medida } from './tipos';

  /** A tabela oficial só fala em gramas. A medida que a clínica ensina aqui volta sozinha da próxima vez. */
  const { alimento, tem, de, onfecha, onpronto }: { alimento: string; tem: Medida[]; de: Origem; onfecha: () => void; onpronto: (m: Medida, quantas: number) => void } = $props();
  const COSTUMA = ['colher de sopa', 'colher de chá', 'xícara', 'copo', 'concha', 'fatia', 'unidade', 'porção'];
  let quantas = $state('1');
  let nome = $state('');
  let gramas = $state('');
  let erro = $state('');
  function guarda(e: SubmitEvent, fecha: () => void): void {
    e.preventDefault();
    const g = leNumero(gramas), n = leQuanto(quantas);
    if (!nome.trim()) erro = 'Qual é a medida?';
    else if (!n) erro = 'Quantas?';
    else if (!g || Number.isNaN(g) || g > 5000) erro = 'Quanto pesa, em gramas?';
    else {
      fecha();
      onpronto({ nome: nome.trim().toLowerCase(), gramas: Math.round((g / n) * 10) / 10 }, n);
    }
  }
  const cada = $derived.by(() => { const g = leNumero(gramas), n = leQuanto(quantas); return g && n && n !== 1 ? `Cada uma pesa ${emGramas(g / n)}.` : ''; });
</script>

<Pop capa="prato" titulo="Medida de {alimento.split(',')[0]!.toLowerCase()}" sub="Escreva uma vez. Da próxima ela já aparece." {de} largura={380} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => guarda(e, fecha)}>
      <div class="linha quebra" role="group" aria-label="Medidas comuns">{#each COSTUMA.filter((c) => !tem.some((m) => m.nome === c)) as c (c)}<button type="button" class="pilula" aria-pressed={nome === c} onclick={(e) => { nome = c; e.currentTarget.closest('form')?.querySelector<HTMLInputElement>('[data-g]')?.focus(); }}>{c}</button>{/each}</div>
      <div class="q"><label class="campo"><span>Quantas</span><input class="entrada" bind:value={quantas} inputmode="decimal" autocomplete="off" /></label><label class="campo"><span>Medida</span><input class="entrada" bind:value={nome} maxlength="40" data-foco autocomplete="off" /></label><label class="campo"><span>Pesa, g</span><input class="entrada" data-g bind:value={gramas} inputmode="decimal" autocomplete="off" /></label></div>
      {#if cada}<p class="miudo">{cada}</p>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo">Usar esta medida</button>
    </form>
  {/snippet}
</Pop>

<style>
  .q {
    display: grid;
    grid-template-columns: 72px minmax(0, 1fr) 84px;
    gap: 10px;
  }
  .quebra {
    gap: 6px;
  }
</style>
