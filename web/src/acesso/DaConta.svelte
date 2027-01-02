<script lang="ts">
  import { diz, type AvisoDaConta } from './daConta';
  import { le, pede } from '../nucleo/api';
  import { prova } from '../nucleo/prova.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Instante } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Desfazer from '../pecas/Desfazer.svelte';
  import Pop from '../pecas/Pop.svelte';
  import PopProva from './PopProva.svelte';

  /** No alto da tela: falta dizer que é você, e o que mexeram na sua conta. Fica até a pessoa dizer que viu. */
  const { faixa }: { faixa: boolean } = $props();
  let itens = $state.raw<AvisoDaConta[]>([]);
  let todos = $state.raw<Origem | null>(null);
  const novos = $derived(itens.filter((a) => !a.visto));
  const eu = $derived(sessao.eu!);
  const quando = (i: Instante): string => `${diaFalado(partes(new Date(i).getTime(), sessao.fuso).dia, partes(Date.now(), sessao.fuso).dia)}, às ${horaDe(i, sessao.fuso)}`;
  $effect(() => {
    if (eu.avisos) void le<{ itens: AvisoDaConta[] }>('/eu/avisos').then((r) => void (itens = r.itens), () => {});
  });
  function vi(): void {
    itens = itens.map((a) => ({ ...a, visto: true }));
    if (sessao.eu) sessao.eu = { ...sessao.eu, avisos: 0 };
    void pede('POST', '/eu/avisos/vistos').catch(() => {});
  }
</script>

{#if faixa}
  {#if eu.prova === 'falta' || eu.prova === 'espera'}<p class="recado sem-papel surge"><span class="cresce"><b>{eu.prova === 'espera' ? 'O seu pedido de PIN novo está esperando.' : 'Confirme que é você.'}</b> {eu.prova === 'espera' ? 'Se lembrar do antigo, é na hora.' : 'Outra pessoa deu a sua senha. Até confirmar, o prontuário fica fechado. A agenda e o cadastro, não.'}</span><button class="bt" onclick={(e) => prova.pede(origemDe(e))}>{eu.prova === 'espera' ? 'Ver' : 'Confirmar'}</button></p>{/if}
  {#if novos[0]}{const d = $derived(diz(novos[0]!, quando))}<p class="recado sem-papel surge" role="status"><span class="cresce"><b>{d.o_que}</b> {alta(quando(novos[0]!.em))}. {d.senao}</span>{#if novos.length > 1}<button class="bt solto" onclick={(e) => (todos = origemDe(e))}>Ver {plural(novos.length, 'aviso', 'avisos')}</button>{/if}<button class="bt solto" onclick={vi}>Entendi</button></p>{/if}
{/if}
{#if todos}
  <Pop capa="ficha" titulo="Avisos da sua conta" de={todos} largura={440} onfecha={() => (todos = null)}>
    {#snippet children(fecha)}
      <ul>{#each itens as a, i (a.id)}{const d = $derived(diz(a, quando))}<li class={['sobe', { visto: a.visto }]} style:--i={i}><b>{d.o_que}</b><small>{alta(quando(a.em))}. {d.senao}</small></li>{/each}</ul>
      <button class="bt tinta todo" data-foco onclick={() => { vi(); fecha(); }}>Entendi</button>
    {/snippet}
  </Pop>
{/if}
{#if prova.quer}<PopProva de={prova.quer.de} depois={prova.quer.depois} onfecha={() => { prova.quer = null; prova.fim(false); }} />{/if}
{#if prova.confirma}<Desfazer titulo="Confirme esta mudança" sub="Quem passa a atender assina e lê prontuário em nome próprio." rotulo="O que acontece" volta={['Quem já atende aqui recebe um aviso.', 'Fica no histórico, com o seu nome e o motivo.', 'A Silvea confere o registro no conselho.']} pede="pin" porque={prova.confirma.porque} acao="Confirmar" onfaz={(o) => prova.confirma!.faz(o)} onfecha={() => prova.confirma?.desiste()} />{/if}

<style>
  .recado {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    padding: 8px 12px 8px 24px;
    background: var(--atencao-suave);
  }
  .recado .cresce {
    min-width: min(260px, 100%);
  }
  b {
    font-weight: 600;
  }
  ul {
    margin-bottom: 16px;
  }
  li {
    padding: 11px 0;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  li.visto b {
    font-weight: 500;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  @media (max-width: 560px) {
    .recado {
      padding-left: 16px;
    }
  }
</style>
