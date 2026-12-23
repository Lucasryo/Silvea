<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { desfazVez } from '../areas/nutricao/volta';
  import type { Grupo } from '../areas/grupos/tipos';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { le, recado } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import { telefone } from '../pacientes/diz';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';

  /** As turmas que a pessoa acompanha. Abrir uma leva para a tábua dela. */
  const id = $derived(rota.pedacos[1]);
  const edita = sessao.pode('EditarProntuario');
  let l = $state.raw<Grupo[] | null>(null);
  let erro = $state('');
  let quais = $state<Grupo['situacao']>('ativo');
  let novo = $state.raw<Origem | null>(null);
  async function busca(): Promise<void> {
    try {
      l = (await le<{ itens: Grupo[] }>('/grupos')).itens;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  $effect(() => {
    void desfazVez();
    if (!id) untrack(() => void busca());
  });
  onMount(() => vigia(['grupo'], () => void (id || busca())));
  const vistos = $derived((l ?? []).filter((g) => g.situacao === quais));
  const temFim = $derived((l ?? []).some((g) => g.situacao === 'encerrado'));
</script>

{#if id}{#await import('../areas/grupos/Aberto.svelte') then { default: Aberto }}{#key id}<Aberto {id} />{/key}{/await}
{:else}
  <h1 class="so-leitor">Grupos</h1>
  <Faixa>
    {#if temFim}<Abas nome="Quais grupos" opcoes={[{ v: 'ativo', t: 'Ativos' }, { v: 'encerrado', t: 'Encerrados' }]} valor={quais} onmuda={(v) => (quais = v)} naFaixa />{/if}
    <span class="cresce"></span>
    {#if edita && l?.length}<button class="bt tinta" onclick={(e) => (novo = origemDe(e))}>Novo grupo</button>{/if}
  </Faixa>
  <div class="pagina pilha">
    {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
    {#if !l}{#if !erro}<Osso n={5} alto={52} />{/if}
    {:else if !l.length}
      <div class="vazia"><h2>Aqui ficam as suas turmas</h2><p class="apoio">A academia, o box ou a turma do clube. Dentro dela você vê a última medida de cada um, quem está sem plano, e faz as medidas e os planos de todos de uma vez.</p>{#if edita}<button class="bt tinta" onclick={(e) => (novo = origemDe(e))}>Criar o primeiro grupo</button>{/if}</div>
    {:else if !vistos.length}<p class="apoio">Nenhum grupo ativo. Os encerrados ficam guardados na outra aba.</p>
    {:else}
      <Tabela nome="Grupos" vez={quais}>
        {#snippet alto()}<th>Grupo</th><th>Gente</th><th class="larga">Falar com</th><th class="larga">Telefone</th>{/snippet}
        {#snippet linhas()}
          {#each vistos as g (g.id)}
            <tr class="toca" data-id={g.id} onclick={naLinha(() => rota.vai(`/grupos/${g.id}`))}>
              <td class="um"><button class="nome" onclick={() => rota.vai(`/grupos/${g.id}`)}>{g.nome}{#if g.onde}<small>{g.onde}</small>{/if}</button></td>
              <td class={['dois', { apagado: !g.pessoas }]}>{g.pessoas ? plural(g.pessoas, 'pessoa', 'pessoas') : 'ninguém ainda'}</td>
              <td class="larga apagado">{g.contato ?? ''}</td>
              <td class="larga">{#if g.telefone}<a href="tel:{g.telefone.replace(/[^\d+]/g, '')}">{telefone(g.telefone)}</a>{/if}</td>
            </tr>
          {/each}
        {/snippet}
      </Tabela>
    {/if}
  </div>
{/if}
{#if novo}{#await import('../areas/grupos/PopGrupo.svelte') then { default: PopGrupo }}<PopGrupo de={novo!} onfecha={() => (novo = null)} onpronto={(g) => rota.vai(`/grupos/${g.id}`)} />{/await}{/if}

<style>
  .nome {
    text-align: left;
  }
  .nome small {
    display: block;
    overflow: hidden;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
    text-overflow: ellipsis;
  }
  .vazia {
    display: grid;
    justify-items: start;
    gap: 6px;
    max-width: 640px;
    padding: 34px 28px;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r-g);
  }
  .vazia .bt {
    margin-top: 8px;
  }
</style>
