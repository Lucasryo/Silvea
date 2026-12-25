<script lang="ts">
  import { onMount } from 'svelte';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { clinicaNova } from '../primeiro/nova';
  import Catalogo from '../relatorios/Catalogo.svelte';
  import Numeros from '../relatorios/Numeros.svelte';
  import ODia from '../relatorios/ODia.svelte';
  import Opinioes from '../relatorios/Opinioes.svelte';
  import Partes from '../relatorios/Partes.svelte';
  import { parteDe } from '../relatorios/partes';
  const parte = $derived(parteDe(rota.pedacos[1], rota.parametros.has('de')));
  const id = $derived(rota.pedacos[1] === 'lista' || rota.pedacos[1] === 'dia' ? undefined : rota.pedacos[1]);
  /** Antes do primeiro horário marcado o relatório do dia seria uma folha de zeros. */
  let nova = $state(false);
  onMount(() => void clinicaNova().then((n) => (nova = n)));
</script>

<h1 class="so-leitor">Relatórios</h1>
{#if parte === 'dia' && nova}
  <Faixa><Partes /></Faixa>
  <div class="pagina">{#await import('../pecas/Previa.svelte') then { default: Previa }}<Previa ver="relatorios" titulo="O relatório do dia se escreve sozinho" texto="Quem veio, quem faltou e o que entrou, numa folha pronta para assinar. Começa no primeiro horário marcado." botao={sessao.pode('EditarAgenda') ? 'Marcar um horário' : undefined} onfaz={() => { pedidos.marcar = { paciente: null }; rota.vai('/agenda'); }} />{/await}</div>
{:else if parte === 'dia'}<ODia />{:else if parte === 'opiniao'}<Opinioes />{:else if id}<Numeros {id} />{:else}<Catalogo />{/if}
