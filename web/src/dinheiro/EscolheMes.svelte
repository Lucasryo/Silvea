<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta } from '../nucleo/tempo';
  import Icone from '../pecas/Icone.svelte';
  import { mesFalado, somaMes } from './mes';
  import type { Mes } from './tipos';
  /** Mês anterior, este, seguinte. */
  const { mes, onmuda, max }: { mes: Mes; onmuda: (m: Mes) => void; max?: Mes } = $props();
</script>

<div class="mes" role="group" aria-label="Mês">
  <button aria-label="Mês anterior" onclick={() => onmuda(somaMes(mes, -1))}><Icone nome="esq" t={18} /></button>
  <output aria-live="polite">{alta(mesFalado(mes, sessao.hoje))}</output>
  <button aria-label="Mês seguinte" disabled={max !== undefined && mes >= max} onclick={() => onmuda(somaMes(mes, 1))}><Icone nome="dir" t={18} /></button>
</div>

<style>
  .mes {
    display: inline-flex;
    align-items: center;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
  }
  button {
    display: grid;
    place-items: center;
    width: var(--alvo);
    height: var(--alvo);
    border-radius: var(--r);
  }
  button:hover:not(:disabled) {
    background: var(--nevoa);
  }
  button:disabled {
    color: var(--linha-forte);
  }
  output {
    min-width: 108px;
    text-align: center;
    font-weight: 600;
  }
</style>
