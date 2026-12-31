<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import PopAdesao from '../clube/PopAdesao.svelte';
  import PopPlano from '../clube/PopPlano.svelte';
  import PopVende from '../clube/PopVende.svelte';
  import { economia, frase, quantas, renova, type Adesao, type Plano } from '../clube/regra';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { le, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, diaCurto } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Id, Lista } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  /** O plano que a própria clínica vende: dinheiro combinado antes de o mês começar. */
  type Parte = 'ativa' | 'atrasada' | 'cancelada';
  let parte = $state<Parte>('ativa');
  let mais = $state.raw<Adesao[]>([]);
  let cursor = $state<string | null>(null);
  type Aberto = { q: 'adesao'; id: Id; de: Origem } | { q: 'vende'; plano: Id | null; de: Origem } | { q: 'plano'; p: Plano | null; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  const planos = new Fonte<{ itens: Plano[]; aviso: string }>(() => le('/clube/planos'));
  const lista = new Fonte<Lista<Adesao>>(async () => {
    const r = await le<Lista<Adesao>>(`/clube/adesoes?situacao=${parte}`);
    mais = [];
    cursor = r.cursor ?? null;
    return r;
  });
  /** Quem deve aparece no topo e na aba, sem precisar procurar linha por linha. */
  const devem = new Fonte<Lista<Adesao>>(() => le('/clube/adesoes?situacao=atrasada'));
  const busca = (): void => {
    void planos.busca();
    void lista.busca();
    void devem.busca();
  };
  $effect(() => {
    void parte;
    untrack(() => void lista.busca());
  });
  onMount(() => {
    void planos.busca();
    void devem.busca();
    const id = rota.parametros.get('abre');
    if (id) pop = { q: 'adesao', id, de: { x: innerWidth, y: 160, w: 0, h: 0 } };
    return vigia(['clube', 'caixa'], busca);
  });
  async function segue(): Promise<void> {
    try {
      const r = await le<Lista<Adesao>>(`/clube/adesoes?situacao=${parte}&cursor=${cursor}`);
      mais = [...mais, ...r.itens];
      cursor = r.cursor ?? null;
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  const p = $derived(planos.dado?.itens ?? []);
  const venda = $derived(p.filter((x) => x.ativo));
  const gente = $derived([...(lista.dado?.itens ?? []), ...mais]);
  const dentro = $derived(p.reduce((t, x) => t + x.pessoas, 0));
  const deve = $derived(devem.dado?.itens ?? []);
  const quantosDevem = $derived(deve.length ? `${deve.length}${devem.dado?.cursor ? ' ou mais' : ''}` : '');
  const cuida = $derived(sessao.pode('EditarFinanceiro'));
  const VAZIO = { ativa: ['Ninguém em um plano ainda', 'Quem volta todo mês costuma gostar de pagar um valor só. Comece por essas pessoas.'], atrasada: ['Nenhuma mensalidade atrasada', 'Quando uma vencer sem entrar no caixa, a pessoa aparece aqui.'], cancelada: ['Ninguém saiu', 'Quem sair aparece aqui, com o motivo, e pode voltar.'] } as const;
</script>

<div class="pagina">
  <header class="linha larga quebra topo">
    <div class="cresce"><h1>{planos.dado ? frase(p) : 'Planos'}</h1>{#if dentro}<p class="apoio">{plural(dentro, 'pessoa está', 'pessoas estão')} em {plural(p.filter((x) => x.pessoas).length, 'plano', 'planos')}. Esse dinheiro já está combinado antes de o mês começar.</p>{/if}</div>
    {#if deve.length}<button class="bt deve" onclick={() => (parte = 'atrasada')}>Ver {quantosDevem} em atraso</button>{/if}
    {#if venda.length}<button class="bt tinta" onclick={(e) => (pop = { q: 'vende', plano: null, de: origemDe(e) })}>Pôr no plano</button>{/if}
  </header>
  {#if planos.erro}<p class="erro" role="alert">{planos.erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}

  {#if planos.dado}
    <div class="planos">
      {#each p as x, i (x.id)}
        <section class={['bandeja', 'sobe', { fora: !x.ativo }]} style:--i={i}>
          <header><b class="cresce corta">{x.nome}</b>{#if !x.ativo}<span class="etiqueta">fora de venda</span>{/if}{#if cuida}<button class="bt solto" onclick={(e) => (pop = { q: 'plano', p: x, de: origemDe(e) })}>Mudar</button>{/if}</header>
          <div class="miolo">
            <p class="valor">{reais(x.preco)}<small class="por">por mês</small></p>
            <ul>{#each x.inclui as c (c.procedimento_id)}<li>{c.nome}<span>{quantas(c)}</span></li>{/each}{#if x.desconto}<li>No que não inclui<span>{x.desconto}% a menos</span></li>{/if}</ul>
            <p class="pe"><b>{plural(x.pessoas, 'pessoa', 'pessoas')}</b>{#if x.por_mes}<span>{reais(x.por_mes)} por mês</span>{:else if economia(x)}<span>{reais(economia(x)!)} menos que a tabela</span>{/if}</p>
          </div>
        </section>
      {/each}
      {#if cuida}<button class="novo" onclick={(e) => (pop = { q: 'plano', p: null, de: origemDe(e) })}><b>Montar um plano</b><span>Preço por mês, o que inclui e o desconto no resto.</span></button>{/if}
    </div>
    <Abas nome="Quem está no plano" valor={parte} onmuda={(v) => (parte = v)} opcoes={[{ v: 'ativa', t: 'Quem está' }, { v: 'atrasada', t: 'Em atraso', n: quantosDevem || undefined }, { v: 'cancelada', t: 'Quem saiu' }]} />
    {#if lista.erro}<p class="erro" role="alert">{lista.erro}</p>
    {:else if gente.length}
      <Tabela nome="Pessoas no plano" vez={gente}>
        {#snippet alto()}<th>Pessoa</th><th>Plano</th><th class="larga">Desde</th><th>{parte === 'cancelada' ? 'Motivo' : 'Próxima mensalidade'}</th><th class="num">Por mês</th>{/snippet}
        {#snippet linhas()}
          {#each gente as a (a.id)}
            <tr class="toca" data-id={a.id} onclick={(e) => (pop = { q: 'adesao', id: a.id, de: origemDe(e) })}>
              <td class="um"><button class="nome">{a.titular.nome}{#if a.pessoas.length > 1}<span>e mais {a.pessoas.length - 1}</span>{/if}</button></td>
              <td class="tres">{a.contrato.nome}</td>
              <td class="larga">{diaCheio(a.inicio)}</td>
              <td class="quatro">{#if a.situacao === 'cancelada'}{a.motivo}{:else if a.atrasadas}<span class="etiqueta critico">{plural(a.atrasadas, 'atrasada', 'atrasadas')}</span>{:else if renova(a, sessao.hoje)}<span class="etiqueta atencao">hora de renovar</span>{:else if a.proxima}<span class="rotulo">vence</span>{diaCurto(a.proxima)}{/if}</td>
              <td class="num dois">{reais(a.contrato.preco)}</td>
            </tr>
          {/each}
        {/snippet}
      </Tabela>
      {#if cursor}<button class="bt" onclick={segue}>Ver mais</button>{/if}
    {:else if lista.dado}<Vazio titulo={VAZIO[parte][0]} texto={VAZIO[parte][1]} />{/if}
    <p class="apoio">{planos.dado.aviso}</p>
  {/if}
</div>

{#if pop?.q === 'adesao'}<PopAdesao id={pop.id} de={pop.de} onfecha={() => (pop = null)} onmudou={busca} />
{:else if pop?.q === 'vende'}<PopVende planos={venda} plano={pop.plano} de={pop.de} aviso={planos.dado?.aviso ?? ''} onfecha={() => pop?.q === 'vende' && (pop = null)} onpronto={(id) => { busca(); pop = { q: 'adesao', id, de: { x: innerWidth, y: 160, w: 0, h: 0 } }; }} />
{:else if pop?.q === 'plano'}<PopPlano p={pop.p} de={pop.de} onfecha={() => (pop = null)} onpronto={busca} />{/if}

<style>
  .pagina {
    display: grid;
    gap: 16px;
    align-content: start;
    grid-template-columns: minmax(0, 1fr);
  }
  .deve {
    color: var(--atencao);
  }
  .rotulo {
    display: none;
    color: var(--tinta-2);
  }
  .planos {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 280px), 1fr));
    gap: 14px;
  }
  .fora .miolo {
    color: var(--tinta-2);
  }
  .por {
    margin-left: 6px;
    font-size: 13px;
    letter-spacing: 0;
  }
  .miolo {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .miolo li {
    display: flex;
    justify-content: space-between;
    gap: 10px;
    padding: 5px 0;
    font-size: 13.5px;
    overflow-wrap: anywhere;
  }
  .miolo li span,
  .pe span {
    color: var(--tinta-2);
    white-space: nowrap;
  }
  .pe {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 2px 10px;
    margin-top: auto;
    padding-top: 10px;
    border-top: 1px solid var(--linha);
    font-size: 13.5px;
  }
  .pe b {
    white-space: nowrap;
    font-weight: 600;
  }
  .novo {
    display: grid;
    align-content: center;
    gap: 3px;
    min-height: 120px;
    padding: 16px;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r-g);
    text-align: left;
  }
  .novo:hover {
    border-color: var(--cor);
    background: var(--suave);
  }
  .novo b {
    font-weight: 600;
  }
  .novo span {
    color: var(--tinta-2);
    font-size: 13.5px;
  }
  /* Sem cabeçalho no celular, a data precisa dizer o que é. */
  @media (max-width: 760px) {
    .rotulo {
      display: inline;
      margin-right: 4px;
    }
    .topo > .cresce {
      flex-basis: 100%;
    }
    .novo {
      min-height: 0;
    }
  }
</style>
