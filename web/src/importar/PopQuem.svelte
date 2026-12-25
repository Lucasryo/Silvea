<script lang="ts">
  import { recado } from '../nucleo/api';
  import type { Id } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { quantas, type Nome, type SemDono } from './mudanca';

  /** O nome que o sistema antigo usava é quem, aqui. Um toque responde por todas as linhas dele. */
  interface Props { q: 'profissional' | 'tipo'; n: SemDono; opcoes: Nome[]; de: Origem; onfecha: () => void; onescolhe: (id: Id) => Promise<void> }
  const { q, n: pergunta, opcoes, de, onfecha, onescolhe }: Props = $props();
  // Respondida, a pergunta sai da lista antes de o cartão acabar de fechar. O nome fica até o fim.
  // svelte-ignore state_referenced_locally
  const n = pergunta;
  let erro = $state('');
  let indo = $state<Id | null>(null);
  async function faz(id: Id, fecha: () => void): Promise<void> {
    if (indo) return;
    indo = id;
    erro = '';
    try {
      await onescolhe(id);
      fecha();
    } catch (e) {
      erro = recado(e);
    }
    indo = null;
  }
</script>

<Pop titulo={q === 'tipo' ? `“${n.nome}” é qual atendimento?` : `“${n.nome}” é quem, aqui?`} sub="{quantas(n.quantas, 'agenda')} {n.quantas === 1 ? 'espera' : 'esperam'} por isto" {de} largura={340} {onfecha}>
  {#snippet children(fecha)}
    <ul>{#each opcoes as o (o.id)}<li><button disabled={Boolean(indo)} onclick={() => faz(o.id, fecha)}><span class="cresce">{o.nome}</span>{#if indo === o.id}<span class="girando"></span>{/if}</button></li>{:else}<li class="apoio">{q === 'tipo' ? 'Nenhum atendimento cadastrado ainda. Crie em Serviços e preços e volte aqui.' : 'Ninguém atende ainda. Cadastre em Equipe e volte aqui.'}</li>{/each}</ul>
    <p class="miudo">{q === 'tipo' ? 'Sem escolher, o horário entra no primeiro atendimento da lista, com o nome antigo escrito nele.' : 'Sem escolher, estes horários ficam de fora, na lista do que falta.'}</p>
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {/snippet}
</Pop>

<style>
  ul {
    max-height: 340px;
    margin: 0 -8px 10px;
    overflow: auto;
  }
  button {
    display: flex;
    align-items: center;
    width: 100%;
    min-height: var(--alvo);
    padding: 6px 12px;
    border-radius: var(--r-p);
  }
  button:hover:not(:disabled) {
    background: var(--nevoa);
  }
</style>
