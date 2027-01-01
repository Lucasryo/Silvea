<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { clinicaNova } from '../primeiro/nova';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaLongo } from '../nucleo/tempo';
  import MeuDia from '../painel/MeuDia.svelte';
  import type { Compromisso } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';

  /** Sem ninguém aberto, Atendimento é o dia de quem atende: a mesma lista da tela Hoje. */
  let pop = $state.raw<{ id: string; de: Origem } | null>(null);
  /** Enquanto ninguém foi marcado nesta clínica, a tela mostra o que ela vai ser. */
  let nova = $state(false);
  onMount(() => void clinicaNova().then((n) => (nova = n)));
  $effect(() => void (nova && agenda.doDia(sessao.hoje).length && (nova = false)));
  const atende = $derived(Boolean(sessao.eu?.usuario.profissional_id) && sessao.pode('EditarProntuario'));
  let celular = $state.raw<{ c: Compromisso; de: Origem } | null>(null);
</script>

<div class="pagina">
  <header><h1>Quem você atende hoje</h1><p class="apoio">{alta(diaLongo(sessao.hoje))}</p></header>
  {#if nova}{#await import('../pecas/Previa.svelte') then { default: Previa }}<Previa ver="atendimento" titulo="A {pal.ato} se escreve aqui" texto="Uma folha em branco para escrever ou ditar, com o que importa ao lado. Encerrou, está assinada." botao={sessao.pode('EditarAgenda') ? 'Marcar o primeiro horário' : undefined} onfaz={() => { pedidos.marcar = { paciente: null }; rota.vai('/agenda'); }} />{/await}
  {/if}
  <!-- Quem já atende começa mesmo sem agenda nenhuma: a prévia mostra, e a busca abre. -->
  {#if !nova || atende}<MeuDia inicio onabre={(c, de) => (pop = { id: c.id, de })} />{/if}
</div>
{#if pop}
  {const x = $derived(pop)}
  {#await import('../agenda/PopCompromisso.svelte') then { default: PopCompromisso }}<PopCompromisso id={x.id} de={x.de} onfecha={() => (pop = null)} onmuda={(id) => { pedidos.muda = id; rota.vai('/agenda'); }} oncelular={(c) => (celular = { c, de: x.de })} />{/await}
{:else if celular}
  {const y = $derived(celular)}
  {#await import('../pecas/PopLink.svelte') then { default: PopLink }}<PopLink assunto="preconsulta" id={y.c.id} paciente={y.c.paciente.id} nome={y.c.paciente.nome} de={y.de} onfecha={() => (celular = null)} />{/await}
{/if}

<style>
  .pagina {
    display: grid;
    gap: 16px;
    align-content: start;
    max-width: 960px;
  }
</style>
