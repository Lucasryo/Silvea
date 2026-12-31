<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { Fonte, tudo, vigia } from '../dinheiro/fonte.svelte';
  import { conta, piso, type Custo } from '../custo/regra';
  import { le } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { duracao } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Id, Procedimento } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Acha from '../pecas/novas/Acha.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import PopNovo from '../precos/PopNovo.svelte';
  import Procedimentos from '../precos/Procedimentos.svelte';
  import { sugeridos } from '../precos/regra';
  import { casa } from '../salas/catalogo';
  import { Catalogo } from '../salas/catalogo.svelte';
  import Tipos from '../salas/Tipos.svelte';

  /** Tudo que a clínica cobra, num lugar só: o que ocupa horário, o que entra à parte e os convênios aceitos. */
  const c = new Catalogo();
  const f = new Fonte(async () => (await tudo<Procedimento>('/procedimentos')).itens);
  const agenda = sessao.pode('VerAgenda');
  const arruma = sessao.pode('GerenciarEquipe');
  const cobra = sessao.pode('ConfigurarFaturamento');
  const tabela = sessao.pode('VerFinanceiro') || sessao.pode('VenderPacote') || sessao.pode('LancarAtendimento');
  const convenios = tabela || sessao.pode('VerFaturamento');
  /** O preço que empata, por serviço. Só para quem vê o dinheiro, e só quando a casa já tem custo e agenda. */
  const dinheiro = sessao.pode('VerFinanceiro');
  const custo = new Fonte(() => le<Custo>('/custo'));
  const k = $derived(custo.dado ? conta(custo.dado) : null);
  const empata = (t: { duracao_min: number }): number | null => (k ? piso(k, t.duracao_min) : null);
  let mexendo = false;
  onMount(() => {
    const para = [agenda ? c.liga() : () => {}, vigia(['procedimento', 'bloqueio'], () => void (mexendo || busca()))];
    if (tabela) void f.busca();
    if (dinheiro) void custo.busca();
    return () => para.forEach((x) => x());
  });
  const busca = (): void => {
    if (tabela) void f.busca();
    if (agenda && !c.indo.size) void c.busca();
  };
  const aba = $derived(convenios && rota.pedacos[1] === 'convenios' ? 'convenios' : 'servicos');
  let acha = $state('');
  let novo = $state<Id | null>(null);
  let pop = $state.raw<{ q: 'novo'; nome: string; de: Origem } | { q: 'reajuste'; de: Origem } | null>(null);
  // A busca pede a janela direto. Só abre quando a lista já veio: ela confere nome repetido.
  $effect(() => {
    if ((agenda && !c.v) || (tabela && !f.dado) || !rota.parametros.has('faz')) return;
    const q = untrack(() => rota.colhe('faz')), de = origemDe(null);
    if (q === 'novo' && ((arruma && agenda) || cobra)) pop = { q, nome: '', de };
    else if (q === 'reajuste' && arruma && cobra) pop = { q, de };
  });
  const tipos = $derived(c.em('tipos'));
  const vistos = $derived(tipos.filter((t) => casa(t, acha)));
  const sem = $derived(tipos.filter((t) => t.preco === null));
  const sugere = $derived(sugeridos(sessao.eu?.areas ?? sessao.areas, [...tipos, ...(f.dado ?? [])]));
  const temPreco = $derived(tipos.some((t) => t.preco) || Boolean(f.dado?.some((p) => p.ativo !== false && p.preco)));
</script>

<h1 class="so-leitor">Serviços e preços</h1>
{#snippet aparte()}
  <div class="aparte">
    {#if tabela}
      {#if f.dado}<Procedimentos {f} busca={acha} {sugere} marcados={tipos} onnovo={(nome, de) => (pop = { q: 'novo', nome, de })} onmexe={(x) => (mexendo = x)} />
      {:else if f.erro}<p class="erro" role="alert">{f.erro} <button class="bt link" onclick={f.busca}>Tentar de novo</button></p>
      {:else}<Osso n={5} />{/if}
    {/if}
  </div>
{/snippet}
<Faixa>
  {#if convenios}<Abas naFaixa nome="Parte da tela" opcoes={[{ v: 'servicos', t: 'Serviços' }, { v: 'convenios', t: 'Convênios' }]} valor={aba} onmuda={(v) => rota.vai(v === 'convenios' ? '/servicos/convenios' : '/servicos', true)} />{/if}
  <span class="cresce"></span>
  {#if aba === 'servicos'}
    {#if dinheiro}<button class="bt largo" onclick={() => rota.vai('/custo')}>Quanto custa abrir a porta</button>{/if}
    <Acha nome="Procurar serviço" dica="Procurar serviço" bind:valor={acha} />
    {#if arruma && cobra && temPreco}<button class="bt" onclick={(e) => (pop = { q: 'reajuste', de: origemDe(e) })}>Reajustar</button>{/if}
    {#if (arruma && agenda) || cobra}<button class="bt tinta" disabled={(agenda && !c.v) || (tabela && !f.dado)} onclick={(e) => (pop = { q: 'novo', nome: '', de: origemDe(e) })}>Serviço novo</button>{/if}
  {/if}
</Faixa>

<div class="pagina">
  {#if aba === 'convenios'}{#await import('../precos/Convenios.svelte') then { default: Convenios }}<Convenios />{/await}
  {:else}
    {#if agenda}
      <section aria-label="Com hora marcada">
        <div class="topo"><h2>Com hora marcada</h2><p class="apoio">{arruma ? 'Escreva direto na linha. O que já foi cobrado não muda.' : 'Quem cuida da clínica muda os preços.'}{#if sem.length && arruma}{' '}<b>{sem.length === 1 ? `${sem[0]!.nome} está sem preço.` : `${plural(sem.length, 'serviço', 'serviços')} sem preço.`}</b>{/if}</p></div>
        {#if c.erro}<p class="erro" role="alert">{c.erro} <button class="bt link" onclick={() => c.busca()}>Tentar de novo</button></p>
        {:else if !c.v}<Osso n={5} />
        {:else if arruma}<Tipos {c} {novo} filtro={acha} depois={aparte} {empata} />
        {:else}
          <ul>{#each vistos as t (t.id)}<li><span class="cresce">{t.nome}<small>{[t.especialidade, duracao(t.duracao_min)].filter(Boolean).join(', ')}</small></span><b>{t.preco === null ? 'Sem preço' : t.preco ? reais(t.preco) : 'Sem custo'}</b></li>{:else}<li class="apoio">Nada com esse nome.</li>{/each}</ul>
        {/if}
      </section>
    {/if}
    {#if !arruma || !agenda || !c.v}{@render aparte()}{/if}
    {#if dinheiro}<button class="bt estreito" onclick={() => rota.vai('/custo')}>Quanto custa abrir a porta</button>{/if}
  {/if}
</div>

{#if pop?.q === 'novo'}<PopNovo {c} tabela={f.dado ?? []} nome={pop.nome} marca={arruma && agenda} aparte={cobra} de={pop.de} onfecha={() => (pop = null)} ontipo={(id) => (novo = id)} onprocedimento={(p) => (f.dado = [...(f.dado ?? []), p])} />
{:else if pop}{const de = $derived(pop.de)}{#await import('../precos/PopReajuste.svelte') then { default: PopReajuste }}<PopReajuste {tipos} tabela={f.dado ?? []} {de} onfecha={() => (pop = null)} onmudou={busca} />{/await}{/if}

<style>
  .pagina {
    display: grid;
    gap: 32px;
    align-content: start;
    grid-template-columns: minmax(0, 1fr);
  }
  section .aparte {
    margin-top: 32px;
  }
  .topo {
    margin-bottom: 12px;
  }
  h2 {
    font-size: 14px;
  }
  .topo b {
    color: var(--atencao);
    font-weight: 600;
  }
  ul {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 48px;
    padding: 4px 16px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  li b {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  /* No celular, a lista vem antes: esta conta se faz uma vez, e o botão dela fica no fim. */
  .estreito {
    display: none;
  }
  @media (max-width: 760px) {
    .largo {
      display: none;
    }
    .estreito {
      display: block;
    }
  }
</style>
