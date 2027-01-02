<script lang="ts">
  import { recado } from '../nucleo/api';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { cnpj, type FichaBase } from './campos';
  import DesdeQuando from './DesdeQuando.svelte';

  /** O dia em que o CNPJ que já está escrito passou a valer. */
  interface Props { ficha: FichaBase; de: Origem; onguarda: (mudou: Record<string, string | null>) => Promise<void>; onfecha: () => void }
  const { ficha, de, onguarda, onfecha }: Props = $props();
  const numero = $derived(String(ficha.cnpj ?? ''));
  const antes = $derived(String(ficha.cnpj_desde ?? ''));
  // svelte-ignore state_referenced_locally
  let v = $state(antes);
  let indo = $state(false);
  let erro = $state('');
  async function manda(fecha: () => void): Promise<void> {
    if (indo) return;
    if (v === antes) return fecha();
    indo = true;
    erro = '';
    try {
      await onguarda({ cnpj_desde: v });
      fecha();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop capa="empresa" titulo="CNPJ {cnpj(numero)}" {de} largura={440} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => { e.preventDefault(); void manda(fecha); }}>
      <DesdeQuando bind:v era={numero} fica={numero} />
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={indo || !v}>{#if indo}<span class="girando"></span>{/if}Guardar</button>
    </form>
  {/snippet}
</Pop>
