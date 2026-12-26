<script lang="ts">
  import type { Snippet } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import Chave from '../modulos/Chave.svelte';
  import { noCampo, reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { porHora } from '../precos/regra';
  import { duracao } from '../nucleo/tempo';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { naLinha } from '../pecas/novas/linha';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { arrasta } from './arrasta';
  import Campo from './Campo.svelte';
  import type { Catalogo } from './catalogo.svelte';
  import { casa, type Tipo as T } from './catalogo';
  import { guardaDias, guardaDuracao, guardaNome, guardaPreco } from './guarda';
  import Tipo from './Tipo.svelte';

  /** Os tipos numa tabela que se escreve no lugar. A linha em que a pessoa está aparece ao lado, como fica na agenda. */
  const { c, novo = null, filtro = '', depois, empata }: { c: Catalogo; novo?: Id | null; filtro?: string; depois?: Snippet; /** O preço abaixo do qual este tempo de sala dá prejuízo. */ empata?: (t: T) => number | null } = $props();
  const lado = new MediaQuery('min-width: 1400px', true);
  const cel = new MediaQuery('max-width: 760px', false);
  const lista = $derived(c.em('tipos'));
  const v = $derived(filtro.trim() ? lista.filter((t) => casa(t, filtro)) : lista);
  /** A hora que mais rende é a régua das outras. */
  const maior = $derived(Math.max(1, ...lista.map((t) => porHora(t) ?? 0)));
  const fora = $derived(c.fora('tipos'));
  let vez = $state<Id | null>(null);
  let pop = $state.raw<{ id: Id; de: Origem } | null>(null);
  const atual = $derived(v.find((t) => t.id === vez) ?? v[0]);
  const aberto = $derived(v.find((t) => t.id === pop?.id));
  const net = $derived(sessao.tem('agendamento_online'));
  $effect(() => {
    if (novo) vez = novo;
  });
  const abre = (t: T, e: MouseEvent): void => {
    vez = t.id;
    if (!lado.current) pop = { id: t.id, de: origemDe(e) };
  };
  const resumo = (t: T): string => [t.especialidade, duracao(t.duracao_min), t.retorno_dias && `volta em ${t.retorno_dias} dias`, !t.profissionais.length && 'ninguém faz ainda'].filter(Boolean).join(', ');
</script>

<div class={['mesa', { lado: lado.current }]}>
  <div class="pega" {@attach arrasta((id, para) => (filtro.trim() ? undefined : c.move('tipos', id, para)))}>
    <Tabela nome="Tipos de atendimento" vez={v.map((t) => t.id).join()}>
      {#snippet alto()}<th class="ordem"><span class="so-leitor">Ordem</span></th><th class="nome">Atendimento</th><th class="dura">Duração</th><th class="num valor-curto">Preço</th><th class="larga num hora" title="O preço dividido pelo tempo">Por hora</th><th class="larga volta">Volta em</th>{#if net}<th class="larga">Na internet</th>{/if}<th class="acao"><span class="so-leitor">Ações</span></th>{/snippet}
      {#snippet linhas()}
        {#each v as t, i (t.id)}
          <tr data-id={t.id} class={{ toca: !lado.current, vez: lado.current && t.id === atual?.id, indo: c.indo.has(t.id) }} onfocusin={() => (vez = t.id)} onclick={naLinha((e) => abre(t, e))}>
            <td class="marca"><button class="punho" data-punho aria-label="{t.nome}, {i + 1}º de {v.length}. Arraste, ou use as setas, para mudar a ordem">{i + 1}</button></td>
            {#if cel.current}
              <td class="um"><button class="nome corta" onclick={(e) => abre(t, e)}><u style:--t={t.cor ?? 'transparent'} class={{ sem: !t.cor }}></u>{t.nome}</button></td>
              <td class="dois"><b>{t.preco === null ? '' : t.preco ? reais(t.preco) : 'Sem custo'}</b></td>
              <td class="tres">{resumo(t)}</td>
            {:else}
              <td class="um"><span class="com-cor"><u style:--t={t.cor ?? 'transparent'} class={{ sem: !t.cor }}></u><Campo valor={t.nome} nome="Nome de {t.nome}" forte onmuda={(x) => guardaNome(c, t, x)} /></span>{#if t.especialidade}<small class="area">{t.especialidade}</small>{/if}</td>
              <td class="dura"><Campo valor={duracao(t.duracao_min)} nome="Duração de {t.nome}" max={12} onmuda={(x) => guardaDuracao(c, t, x)} /></td>
              {const m = $derived(t.preco ? empata?.(t) : null)}<td class="valor-curto"><Campo valor={noCampo(t.preco)} nome="Preço de {t.nome}, em reais" modo="decimal" dir vazio dica="Sem preço" max={14} onmuda={(x) => guardaPreco(c, t, x)} />{#if m && t.preco! < m}<small class="perde" title="Pelo tempo de sala e pelo que vai junto">perde abaixo de {reais(m)}</small>{/if}</td>
              {const h = $derived(porHora(t))}<td class="larga num hora">{#if h}<span title="{reais(t.preco!)} em {duracao(t.duracao_min)}">{reais(h)}<i class={{ mais: h === maior }} style:--p={h / maior}></i></span>{/if}</td>
              <td class="larga volta"><Campo valor={t.retorno_dias ? `${t.retorno_dias} dias` : ''} nome="Retorno de {t.nome}, em dias" vazio dica="Não volta" max={8} onmuda={(x) => guardaDias(c, t, x)} /></td>
              {#if net}<td class="larga"><Chave nome="Marcar {t.nome} pela internet" on={t.online} espera={c.indo.has(t.id)} onmuda={() => c.muda('tipos', t, { online: !t.online }, t.online ? `${t.nome} sai da internet.` : `${t.nome} pode ser marcado pela internet.`)} /></td>{/if}
              <td class="acao">{#if !lado.current}<button class="bt solto so" aria-label="Cor, preparo e quem faz {t.nome}" onclick={(e) => abre(t, e)}><Icone nome="dir" /></button>{:else}<button class="bt solto so sai" aria-label="Tirar {t.nome} de uso" disabled={lista.length < 2} title={lista.length < 2 ? 'A agenda precisa de pelo menos um' : 'Tirar de uso'} onclick={() => c.muda('tipos', t, { ativo: false }, `${t.nome} saiu de uso. O que já está marcado continua.`)}><Icone nome="x" /></button>{/if}</td>
            {/if}
          </tr>
        {/each}
      {/snippet}
    </Tabela>
    {#if !v.length}<p class="apoio nada">{filtro.trim() ? 'Nada com esse nome.' : 'Nenhum ainda.'}</p>{/if}
    {#if fora.length}
      <details><summary>{fora.length === 1 ? '1 atendimento fora de uso' : `${fora.length} atendimentos fora de uso`}</summary>
        <ul>{#each fora as t (t.id)}<li><span class="cresce">{t.nome}</span><button class="bt solto" onclick={() => c.muda('tipos', t, { ativo: true }, `${t.nome} voltou.`)}>Voltar a usar</button></li>{/each}</ul>
      </details>
    {/if}
    {@render depois?.()}
  </div>
  {#if lado.current && atual}
    <aside class="bandeja" aria-label="{atual.nome} na agenda"><header>Como fica na agenda</header><div class="miolo">{#key atual.id}<Tipo {c} t={atual} />{/key}</div></aside>
  {/if}
</div>
{#if pop && aberto}<Pop titulo={aberto.nome} de={pop.de} tipo="gaveta" largura={420} onfecha={() => (pop = null)}>{#snippet children(fecha)}{#key aberto.id}<Tipo {c} t={aberto} tudo onsaiu={fecha} />{/key}{/snippet}</Pop>{/if}

<style>
  .lado {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: 16px;
    align-items: start;
  }
  aside {
    position: sticky;
    top: 76px;
    max-height: calc(100dvh - 92px);
  }
  aside .miolo {
    padding: 12px;
    overflow: auto;
  }
  .ordem {
    width: 44px;
  }
  .com-cor {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .com-cor > :global(.campo-vivo) {
    flex: 1;
  }
  u {
    display: inline-block;
    width: 10px;
    height: 10px;
    flex: none;
    margin-right: 6px;
    border-radius: 3px;
    background: var(--t);
  }
  .com-cor u {
    margin: 0;
  }
  .area {
    display: block;
    padding: 0 10px 3px 24px;
    color: var(--tinta-3);
    font-size: 12px;
  }
  .sem {
    box-shadow: inset 0 0 0 1px var(--linha-forte);
  }
  td.dura,
  td.valor-curto,
  td.volta {
    padding-inline: 3px;
  }
  .dura {
    min-width: 82px;
  }
  .valor-curto {
    min-width: 86px;
  }
  .perde {
    display: block;
    padding: 0 10px 2px;
    color: var(--critico);
    font-size: 12px;
    text-align: right;
    white-space: nowrap;
  }
  .hora {
    min-width: 92px;
  }
  .hora span {
    display: inline-grid;
    gap: 3px;
    color: var(--tinta-2);
    font-weight: 400;
  }
  .hora i {
    width: 64px;
    height: 3px;
    border-radius: 2px;
    background: linear-gradient(var(--linha-forte) 0 0) left / calc(var(--p) * 100%) 100% no-repeat, var(--linha);
    transition: background-size 320ms var(--curva);
  }
  .hora .mais {
    background-image: linear-gradient(var(--cor) 0 0);
  }
  .nada {
    padding: 14px;
  }
  .volta {
    min-width: 93px;
  }
  th.num {
    padding-right: 13px;
  }
  .vez td {
    background: var(--suave);
  }
  /* A sobra da tabela vai para o nome. */
  th.nome {
    width: 99%;
  }
  .indo {
    opacity: 0.75;
  }
  .sai {
    color: var(--tinta-3);
  }
  .sai:hover {
    color: var(--tinta);
  }
  details {
    margin-top: 12px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  summary {
    display: flex;
    align-items: center;
    min-height: 44px;
    padding: 0 14px;
    color: var(--tinta-2);
    font-size: 13px;
    cursor: pointer;
  }
  li {
    display: flex;
    align-items: center;
    min-height: 46px;
    padding: 4px 8px 4px 14px;
    border-top: 1px solid var(--linha);
    color: var(--tinta-2);
  }
  b {
    font-weight: 600;
  }
  .nome.corta {
    display: block;
    width: 100%;
    text-align: left;
  }
</style>
