<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCurto, diaFalado, segunda, somaDias } from '../nucleo/tempo';
  import type { Id } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Icone from '../pecas/Icone.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import VerPapel from '../papel/VerPapel.svelte';
  import { agenda } from './estado.svelte';
  import { visao } from './visao.svelte';

  /** A agenda no papel. Começa pelo que está na tela, e o papel muda junto com a escolha. */
  const { de, onfecha, inicial }: { de: Origem | undefined; onfecha: () => void; /** O que já foi pedido em palavras. */ inicial?: { dia: string; quanto: 'dia' | 'semana'; quem: Id | '' } } = $props();
  // svelte-ignore state_referenced_locally
  const dia = inicial?.dia ?? (visao.dia || sessao.hoje);
  // svelte-ignore state_referenced_locally
  let quanto = $state<'dia' | 'semana'>(inicial?.quanto ?? visao.modo);
  // svelte-ignore state_referenced_locally
  let quem = $state<Id | ''>(inicial ? inicial.quem : visao.modo === 'semana' ? (visao.profId ?? '') : '');
  /** A folha fica no balcão, à vista de quem passa: a observação só sai quando a pessoa pede, a cada vez. */
  let notas = $state(false);
  const desde = $derived(quanto === 'dia' ? dia : segunda(dia));
  const caminho = $derived(`/agenda/papel?de=${desde}&dias=${quanto === 'dia' ? 1 : 7}${quem ? `&profissional_id=${quem}` : ''}${notas ? '&notas=true' : ''}`);
  const sub = $derived(quanto === 'dia' ? alta(diaFalado(dia, sessao.hoje)) : `De ${diaCurto(desde)} a ${diaCurto(somaDias(desde, 6))}`);
</script>

<VerPapel titulo="Imprimir a agenda" {sub} folhas={[{ nome: 'Agenda', caminho }]} {de} {onfecha}>
  {#snippet escolha()}
    <div class="linha quebra">
      <Segmento nome="Quanto imprimir" opcoes={[{ v: 'dia', t: 'O dia' }, { v: 'semana', t: 'A semana' }]} valor={quanto} onmuda={(v) => (quanto = v)} />
      {#if agenda.profissionais.length > 1}<select class="entrada" aria-label="De quem" bind:value={quem}><option value="">Todos que atendem</option>{#each agenda.profissionais as p (p.id)}<option value={p.id}>{p.nome}</option>{/each}</select>{/if}
      <button type="button" class="bt" aria-pressed={notas} onclick={() => (notas = !notas)}>{#if notas}<Icone nome="certo" />{/if}Com as observações</button>
    </div>
    {#if notas}<p class="apoio">A observação do horário fica à vista de quem pegar a folha.</p>{/if}
  {/snippet}
</VerPapel>

<style>
  select {
    flex: 1 1 200px;
    width: auto;
    max-width: 320px;
  }
  @media (max-width: 760px) {
    select {
      max-width: none;
    }
  }
</style>
