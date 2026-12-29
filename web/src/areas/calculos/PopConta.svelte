<script lang="ts">
  import type { Origem } from '../../pecas/lugar';
  import Pop from '../../pecas/Pop.svelte';
  import Aberta from './Aberta.svelte';
  import type { Contas } from './estado.svelte';

  interface Props { id: string; contas: Contas; atendimento: string | null; leitura: boolean; de?: Origem | undefined; ontexto?: ((frase: string) => (() => void) | undefined) | undefined; onfecha: () => void; onguardou?: (() => void) | undefined }
  const { id, contas, atendimento, leitura, de, ontexto, onfecha, onguardou }: Props = $props();
  const c = $derived(contas.lista?.find((x) => x.id === id));
</script>

<Pop titulo={c?.nome ?? 'Conta'} {de} largura={460} {onfecha}>
  {#snippet children(fecha)}
    {#if c}<Aberta {c} {contas} {atendimento} {leitura} {ontexto} {onguardou} onpronto={fecha} />{:else}<p class="apoio">Esta conta não vale mais com estes números.</p>{/if}
  {/snippet}
</Pop>
