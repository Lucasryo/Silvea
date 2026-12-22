<script lang="ts">
  import { le } from '../nucleo/api';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Paciente } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { NomeIcone } from '../pecas/icones';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import PopLink from '../pecas/PopLink.svelte';

  /** O que se faz com a ficha de vez em quando. O de todo dia está na faixa. */
  const { p, nome, de, onfecha, onmudou }: { p: Paciente; nome: string; de: Origem; onfecha: () => void; onmudou: (p: Paciente) => void } = $props();
  type Q = '' | 'anual' | 'tarefa' | 'juntar' | 'levar' | 'viu' | 'mudou' | 'marcar' | 'papel';
  let q = $state<Q>('');
  const eu = $derived({ id: p.id, nome });
  const itens = $derived(
    (
      [
        [sessao.pode('EditarAgenda') && sessao.tem('agendamento_online'), 'agenda', 'Mandar para marcar sozinho', 'marcar'],
        [sessao.pode('Prescrever'), 'receita', 'Fazer uma receita', () => { pedidos.receita = { paciente: eu, atendimento_id: null, frases: [] }; rota.vai('/receita'); }],
        [sessao.pode('VerDocumentos'), 'documento', 'Fazer um documento', () => rota.vai(`/documentos/novo?paciente=${p.id}`)],
        [sessao.pode('ReceberNoBalcao') || sessao.pode('EditarFinanceiro') || sessao.pode('VerFinanceiro'), 'nota', 'Recibo para o imposto de renda', 'anual'],
        [sessao.tem('recados'), 'conversa', 'Mandar recado à equipe', () => { pedidos.recado = eu; rota.vai('/interno'); }],
        [sessao.tem('recados'), 'certo', 'Criar uma tarefa', 'tarefa'],
        [sessao.pode('EditarPaciente') && !p.junto_de, 'gente', 'Juntar com outra ficha', 'juntar'],
        [true, 'papel', 'Imprimir a ficha', 'papel'],
        [true, 'baixa', 'Levar tudo da ficha', 'levar'],
        [true, 'historia', 'O que mudou nesta ficha', 'mudou'],
        [sessao.pode('VerAuditoria'), 'olho', 'Quem abriu o prontuário', 'viu'],
      ] as [boolean, NomeIcone, string, Q | (() => void)][]
    ).filter((x) => x[0]),
  );
</script>

{#if !q}
  <Pop titulo="Mais ações" limpo {de} largura={276} {onfecha}>
    {#snippet children(fecha)}
      <div class="itens" role="group" aria-label="Mais ações">
        {#each itens as [, i, t, f], n (t)}<button data-foco={n ? undefined : true} onclick={() => { if (typeof f === 'string') q = f; else { fecha(); f(); } }}><Icone nome={i} t={18} />{t}</button>{/each}
      </div>
    {/snippet}
  </Pop>
{:else if q === 'juntar'}{#await import('./PopJuntar.svelte') then { default: PopJuntar }}<PopJuntar fica={p.id} {nome} {de} {onfecha} onjuntou={(id) => (id === p.id ? void le<Paciente>(`/pacientes/${id}`).then(onmudou, () => {}) : rota.vai(`/pacientes/${id}`))} />{/await}
{:else if q === 'anual'}{#await import('../recibos/PopAnual.svelte') then { default: PopAnual }}<PopAnual paciente={p.id} {nome} {de} {onfecha} />{/await}
{:else if q === 'levar'}{#await import('./PopLevar.svelte') then { default: PopLevar }}<PopLevar id={p.id} {nome} {de} {onfecha} />{/await}
{:else if q === 'mudou'}{#await import('../desfazer/Historia.svelte') then { default: Historia }}<Pop titulo="O que mudou" sub={nome} tipo="gaveta" largura={460} {de} {onfecha}>{#snippet children()}<Historia filtro="paciente_id={p.id}" vazio="Nada mudou nesta ficha ainda." />{/snippet}</Pop>{/await}
{:else if q === 'marcar'}<PopLink assunto="agendar" id={p.id} {nome} {de} {onfecha} />
{:else if q === 'papel'}{#await import('./PopFichas.svelte') then { default: PopFichas }}<PopFichas paciente={eu} {de} {onfecha} />{/await}
{:else if q === 'viu'}{#await import('./PopQuemViu.svelte') then { default: PopQuemViu }}<PopQuemViu id={p.id} {nome} {de} {onfecha} />{/await}
{:else}{#await import('../interno/PopTarefa.svelte') then { default: PopTarefa }}<PopTarefa paciente={eu} {de} {onfecha} oncriou={() => {}} />{/await}{/if}

<style>
  .itens {
    display: grid;
    margin: -8px;
  }
  button {
    display: flex;
    align-items: center;
    gap: 11px;
    min-height: max(var(--alvo), 38px);
    padding: 0 10px;
    border-radius: var(--r);
  }
  button:hover,
  button:focus-visible {
    background: var(--nevoa);
  }
  button > :global(svg) {
    color: var(--tinta-2);
  }
</style>
