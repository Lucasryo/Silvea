<script lang="ts">
  import { rota } from '../nucleo/rota.svelte';
  import Catalogo from '../relatorios/Catalogo.svelte';
  import Numeros from '../relatorios/Numeros.svelte';
  import ODia from '../relatorios/ODia.svelte';
  import Opinioes from '../relatorios/Opinioes.svelte';
  import { parteDe } from '../relatorios/partes';
  const parte = $derived(parteDe(rota.pedacos[1], rota.parametros.has('de')));
  const id = $derived(rota.pedacos[1] === 'lista' || rota.pedacos[1] === 'dia' ? undefined : rota.pedacos[1]);
</script>

<h1 class="so-leitor">Relatórios</h1>
{#if parte === 'dia'}<ODia />{:else if parte === 'opiniao'}<Opinioes />{:else if id}<Numeros {id} />{:else}<Catalogo />{/if}
