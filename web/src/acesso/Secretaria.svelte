<script lang="ts">
  import { onMount } from 'svelte';
  import Grupo from '../config/Grupo.svelte';
  import Item from '../config/Item.svelte';
  import { AUMENTAR } from '../ligacoes/cheio';
  import { le } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';

  /** Quem atende sozinho e quer alguém no balcão. Cabe no plano, cria o acesso; não cabe, o plano abre já com lugar para mais uma. */
  let cabe = $state<boolean | null>(null);
  onMount(() => void le<{ limites: { id: string; usado: number; teto: number | null }[] }>('/plano').then((r) => {
    const p = r.limites.find((l) => l.id === 'pessoas');
    cabe = !p || p.teto === null || p.usado < p.teto;
  }, () => void (cabe = true)));
</script>

{#if cabe !== null}
  <Grupo titulo="Equipe">
    <Item id="secretaria" nome="Preciso de uma secretária" diz={cabe ? 'Ela marca, confirma e recebe por você, com a senha dela e sem abrir o prontuário.' : 'Ela marca, confirma e recebe por você, sem abrir o prontuário. O seu plano é de uma pessoa: veja quanto muda antes de trocar.'}><button class="bt" onclick={() => rota.vai(cabe ? '/equipe?nova=1' : AUMENTAR)}>{cabe ? 'Criar o acesso' : 'Ver o plano'}</button></Item>
  </Grupo>
{/if}
