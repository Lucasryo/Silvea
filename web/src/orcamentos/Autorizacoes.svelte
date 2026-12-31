<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import type { Fonte } from '../dinheiro/fonte.svelte';
  import type { Guia, SituacaoGuia } from '../dinheiro/tipos';
  import Tubo from '../dinheiro/Tubo.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto } from '../nucleo/tempo';
  import { plural, semAcento } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Acha from '../pecas/novas/Acha.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import PopGuia from './PopGuia.svelte';
  import { GUIAS, prazo, urgencia } from './regra';

  /** As guias dos convênios, na ordem do que acaba primeiro. */
  const { f }: { f: Fonte<Guia[]> } = $props();
  let pop = $state.raw<{ g: Guia; de: Origem } | null>(null);
  let parte = $state<SituacaoGuia | 'todas'>('todas');
  let busca = $state('');
  const todas = $derived([...(f.dado ?? [])].sort((a, b) => urgencia(b, sessao.hoje) - urgencia(a, sessao.hoje)));
  const abas = $derived([{ v: 'todas' as const, t: 'Todas', n: todas.length }, ...GUIAS.map((c) => ({ v: c.v, t: c.t, n: todas.filter((g) => g.situacao === c.v).length }))]);
  const v = $derived.by(() => {
    const p = semAcento(busca).split(/\s+/);
    return todas.filter((g) => (parte === 'todas' || g.situacao === parte) && p.every((x) => semAcento(`${g.paciente.nome} ${g.descricao} ${g.convenio.nome}`).includes(x)));
  });
  let quantos = $state(50);
  const SELO: Record<SituacaoGuia, [string, string]> = { pedida: ['Esperando', ''], autorizada: ['Autorizada', 'feito'], negada: ['Negada', 'critico'], vencida: ['Vencida', ''], usada: ['Usada', ''] };
  const ACAO: Record<string, string> = { pedida: 'Anotar resposta', autorizada: 'Usar sessão', negada: 'O que fazer', vencida: 'Renovar' };
</script>

{#if f.dado}
  <div class="controle"><Abas nome="Situação" opcoes={abas} valor={parte} onmuda={(p) => { parte = p; quantos = 50; }} /><span class="cresce"></span><Acha nome="Procurar guia" dica="{pal.Um} ou convênio" bind:valor={busca} /></div>
  {#if v.length}
    <Tabela nome="Autorizações" vez={v}>
      {#snippet alto()}<th>{pal.Um}</th><th class="larga">Convênio</th><th class="larga">Pedida em</th><th class="larga">Sessões</th><th>Prazo</th><th>Estado</th><th class="acao"><span class="so-leitor">Ação</span></th>{/snippet}
      {#snippet linhas()}
        {#each v.slice(0, quantos) as g (g.id)}
          {const p = $derived(prazo(g, sessao.hoje))}
          <tr data-id={g.id} class="toca" onclick={naLinha((e) => (pop = { g, de: origemDe(e.target as Element) }))}>
            <td class="um"><button class="nome" onclick={(e) => (pop = { g, de: origemDe(e) })}>{g.paciente.nome}<span>{g.descricao}</span></button></td>
            <td class="larga apagado convenio">{g.convenio.nome}</td>
            <td class="larga apagado">{diaCurto(g.pedida_em)}</td>
            <td class="larga">{#if g.sessoes && g.situacao !== 'pedida'}<span class="sess" title="{g.usadas} de {plural(g.sessoes, 'sessão usada', 'sessões usadas')}"><span class="tubinho"><Tubo p={g.usadas / g.sessoes} alto={5} /></span>{g.usadas} de {g.sessoes}</span>{/if}</td>
            <td class={['tres', p.tom || 'apagado']}>{p.t}</td>
            <td class="quatro"><span class="etiqueta {SELO[g.situacao][1]}">{SELO[g.situacao][0]}</span></td>
            <td class="acao">{#if ACAO[g.situacao]}<button class="bt" aria-label="{ACAO[g.situacao]}: {g.paciente.nome}" onclick={(e) => (pop = { g, de: origemDe(e) })}>{ACAO[g.situacao]}</button>{/if}</td>
          </tr>
        {/each}
      {/snippet}
    </Tabela>
    {#if v.length > quantos}<button class="bt mais" onclick={() => (quantos += 50)}>Mostrar mais {Math.min(50, v.length - quantos)}</button>{/if}
  {:else}<p class="nada">{busca ? 'Nada com esse filtro.' : parte === 'todas' ? 'Quando alguém pedir uma autorização, ela aparece aqui com os dias que passaram e o prazo do recurso.' : GUIAS.find((x) => x.v === parte)?.vazio}</p>{/if}
{:else if f.erro}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt tinta" onclick={f.busca}>Tentar de novo</button></Vazio>
{:else}<Osso />{/if}

{#if pop}{#key pop.g.id}<PopGuia g={f.dado?.find((x) => x.id === pop!.g.id) ?? pop.g} de={pop.de} onfecha={() => (pop = null)} onmudou={f.busca} />{/key}{/if}

<style>
  td.convenio.convenio {
    max-width: 180px;
  }
  .controle {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .sess {
    display: flex;
    align-items: center;
    gap: 9px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .tubinho {
    width: 64px;
  }
  .atencao {
    color: var(--atencao);
    font-weight: 550;
  }
  .critico {
    color: var(--critico);
    font-weight: 550;
  }
  td.um + td {
    max-width: 200px;
  }
  .acao .bt {
    min-width: 124px;
  }
  @media (max-width: 760px) {
    .controle > .cresce {
      display: none;
    }
  }
  .mais {
    justify-self: start;
  }
  .nada {
    padding: 22px 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    color: var(--tinta-2);
  }
</style>
