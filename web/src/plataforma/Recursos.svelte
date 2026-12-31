<script lang="ts">
  import { onMount } from 'svelte';
  import { GRUPOS } from '../modulos/regra';
  import { le, recado } from '../nucleo/api';
  import { plural, semAcento } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Acha from '../pecas/novas/Acha.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Quem from '../pecas/novas/Quem.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import Fileira from './Fileira.svelte';
  import { dizAlcance, dizMapa, seAdministra, type Recurso } from './recursos';

  /** Cada recurso e em quais clínicas ele está. Tocar abre onde se libera, empresta e para. */
  const { abre = null, pedidos = false, onmexeu }: { abre?: string | null; /** Chega no que alguém pediu. */ pedidos?: boolean; onmexeu: () => void } = $props();
  let v = $state.raw<Recurso[] | null>(null);
  let casas = $state.raw<{ id: Id; nome: string }[]>([]);
  let erro = $state('');
  // svelte-ignore state_referenced_locally
  let aba = $state<'todos' | 'pedidos' | 'parte' | 'nenhuma'>(pedidos ? 'pedidos' : 'todos');
  let busca = $state('');
  // svelte-ignore state_referenced_locally
  let pop = $state.raw<{ id: string; de?: Origem } | null>(abre ? { id: abre } : null);
  async function carrega(): Promise<void> {
    try {
      const r = await le<{ itens: Recurso[]; clinicas: typeof casas }>('/plataforma/recursos');
      casas = r.clinicas;
      v = r.itens.filter(seAdministra);
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => void carrega());
  const CABE = { todos: () => true, pedidos: (r: Recurso) => r.pediram > 0, parte: (r: Recurso) => r.alcance === 'parte', nenhuma: (r: Recurso) => r.alcance === 'nenhuma' };
  const n = (a: keyof typeof CABE): number => (v ?? []).filter(CABE[a]).length;
  const vistos = $derived((v ?? []).filter((r) => CABE[aba](r) && semAcento(`${r.nome} ${r.texto}`).includes(semAcento(busca.trim()))));
  const grupos = $derived(GRUPOS.map((g) => ({ ...g, m: vistos.filter((r) => r.grupo === g.v) })).filter((g) => g.m.length));
  const nomes = $derived(casas.map((c) => c.nome));
</script>

<Faixa>
  <Abas nome="Quais recursos" opcoes={[{ v: 'todos', t: 'Todos' }, { v: 'pedidos', t: 'Pedidos', n: v ? n('pedidos') : undefined, ponto: n('pedidos') > 0 }, { v: 'parte', t: 'Saindo aos poucos', n: v ? n('parte') : undefined }, { v: 'nenhuma', t: 'Parados', n: v ? n('nenhuma') : undefined }]} valor={aba} onmuda={(x) => (aba = x)} naFaixa />
  <span class="cresce"></span>
  <Acha bind:valor={busca} nome="Achar recurso" dica="Achar recurso" />
</Faixa>
<div class="pagina-p">
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={carrega}>Tentar de novo</button></p>
  {:else if !v}<Osso n={10} />
  {:else if vistos.length}
    <p class="legenda"><Fileira mapa="u" />usa <Fileira mapa="p" />pode e não usa <Fileira mapa="f" />de fora<span class="apoio">Uma gota por clínica, {plural(casas.length, 'clínica', 'clínicas')}.</span></p>
    <Tabela nome="Recursos" vez={aba}>
      {#snippet alto()}<th>Recurso</th><th>Clínicas</th><th>Até onde vai</th>{/snippet}
      {#snippet linhas()}{#each grupos as g (g.v)}
        <tr class="dia"><td class="inteira" colspan="3">{g.t}</td></tr>
        {#each g.m as r (r.id)}
          <tr class="toca" data-id={r.id} onclick={naLinha((e) => (pop = { id: r.id, de: origemDe(e) }))}>
            <td class="um"><Quem nome={r.nome} sub={r.motivo ?? r.texto} fraco={r.alcance === 'nenhuma'} onabre={(e) => (pop = { id: r.id, de: origemDe(e) })} /></td>
            <td class="tres"><Fileira mapa={r.mapa} {nomes} /><small>{dizMapa(r.mapa)}{r.experimentam ? `, ${r.experimentam} experimentando` : ''}</small></td>
            <td class="dois alcance">{#if r.alcance !== 'todas'}<span class={['etiqueta', r.alcance === 'nenhuma' ? 'critico' : 'cor']}>{dizAlcance(r)}</span>{:else}Em todas{/if}{#if r.pediram}<small class="pedem">{plural(r.pediram, 'pedido', 'pedidos')} sem resposta</small>{/if}</td>
          </tr>
        {/each}
      {/each}{/snippet}
    </Tabela>
  {:else if busca.trim()}<Vazio titulo={`Nenhum recurso com "${busca.trim()}"`} texto="Procure pelo nome ou pelo que ele faz." />
  {:else}<Vazio titulo={aba === 'pedidos' ? 'Nenhum pedido esperando' : aba === 'parte' ? 'Nada saindo aos poucos' : 'Nenhum recurso parado'} texto={aba === 'pedidos' ? 'Quando a gerência de uma clínica quer um recurso que o plano dela não leva, o pedido aparece aqui.' : aba === 'parte' ? 'Abra um recurso e escolha Aos poucos para liberar primeiro a algumas clínicas.' : 'Se algo der errado, abra o recurso e escolha Parar: ele some de todas as clínicas na hora.'} />{/if}
</div>
{#if pop}{#await import('./PopRecurso.svelte') then { default: PopRecurso }}<PopRecurso id={pop!.id} de={pop!.de} onfecha={() => (pop = null)} onmudou={() => { void carrega(); onmexeu(); }} />{/await}{/if}

<style>
  small {
    display: block;
    margin-top: 2px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .legenda {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-bottom: 14px;
    font-size: 13px;
  }
  .legenda :global(.fileira:not(:first-child)) {
    margin-left: 10px;
  }
  .legenda .apoio {
    margin-left: auto;
  }
  .pedem {
    color: var(--atencao);
    font-weight: 550;
  }
  @media (max-width: 760px) {
    small {
      white-space: normal;
    }
    .legenda .apoio {
      display: none;
    }
    .alcance:not(:has(.etiqueta, .pedem)) {
      display: none !important;
    }
  }
</style>
