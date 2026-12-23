<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import EscolheMes from '../dinheiro/EscolheMes.svelte';
  import { Fonte, tudo, vigia } from '../dinheiro/fonte.svelte';
  import { mesDe, mesFalado, primeiroDia, ultimoDia } from '../dinheiro/mes';
  import type { Mes } from '../dinheiro/tipos';
  import { reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto } from '../nucleo/tempo';
  import { plural, semAcento } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Acha from '../pecas/novas/Acha.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import PopRecibo from './PopRecibo.svelte';
  import { valem } from './regra';
  import type { Recibo } from './tipos';

  /** Todos os números, na ordem, com os que não valem mais: a contagem não tem buraco. */
  let mes = $state<Mes>(mesDe(sessao.hoje));
  let ver = $state<'valem' | 'cancelados' | 'todos'>('todos');
  let acha = $state('');
  const f = new Fonte(async () => {
    const m = mes;
    return { mes: m, itens: (await tudo<Recibo>(`/recibos?de=${primeiroDia(m)}&ate=${ultimoDia(m)}`)).itens };
  });
  $effect(() => {
    void mes;
    void f.busca();
    return vigia(['recibo'], f.busca);
  });
  const lista = $derived.by(() => {
    const p = semAcento(acha.trim());
    return (f.dado?.itens ?? []).filter((r) => (ver === 'todos' || Boolean(r.cancelado_em) === (ver === 'cancelados')) && (!p || semAcento(`${r.numero} ${r.pagador} ${r.paciente ?? ''} ${reais(r.valor)}`).includes(p)));
  });
  const bons = $derived(valem(lista));
  const soma = $derived(bons.reduce((s, r) => s + (r.tipo === 'estorno' ? -r.valor : r.valor), 0));
  let pop = $state.raw<{ r: Recibo; de: Origem } | null>(null);
  const abre = (r: Recibo, de: Origem): void => void (pop = { r, de });
</script>

<div class="controle">
  <EscolheMes {mes} onmuda={(m) => (mes = m)} max={mesDe(sessao.hoje)} />
  <span class="cresce"></span>
  <Segmento nome="Quais" opcoes={[{ v: 'todos', t: 'Todos' }, { v: 'valem', t: 'Valem' }, { v: 'cancelados', t: 'Cancelados' }]} valor={ver} onmuda={(v) => (ver = v)} />
  <Acha nome="Procurar recibo" dica="Número, nome ou valor" bind:valor={acha} />
</div>
{#if f.erro && !f.dado}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt tinta" onclick={f.busca}>Tentar de novo</button></Vazio>
{:else if !f.dado}<Osso n={6} />
{:else if lista.length}
  <Tabela nome="Recibos de {mesFalado(mes, sessao.hoje)}" vez={lista}>
    {#snippet alto()}<th>Número</th><th>Quem pagou</th><th class="larga">{pal.Um}</th><th>Pago em</th><th>Estado</th><th class="num">Valor</th>{/snippet}
    {#snippet linhas()}
      {#each lista as r (r.id)}
        <tr data-id={r.id} class={['toca', { riscado: r.cancelado_em }]} onclick={naLinha((e) => abre(r, origemDe(e.target as Element)))}>
          <td class="tres apagado">{r.numero}</td>
          <td class="um"><button class="nome" onclick={(e) => abre(r, origemDe(e))}>{r.pagador}<span>{r.tipo === 'estorno' ? 'devolução' : r.lancamentos.length > 1 ? `${r.lancamentos.length} pagamentos` : ''}</span></button></td>
          <td class="larga apagado">{r.paciente && r.paciente !== r.pagador ? r.paciente : ''}</td>
          <td class="apagado">{diaCurto(r.pago_em)}</td>
          <td class="quatro">{#if r.cancelado_em}<span class="etiqueta" title={r.cancelado_motivo}>{r.refeito_por ? 'Refeito' : 'Cancelado'}</span>{:else}<span class="etiqueta feito">Vale</span>{/if}</td>
          <td class="num dois">{r.tipo === 'estorno' ? '\u2212 ' : ''}{reais(r.valor)}</td>
        </tr>
      {/each}
    {/snippet}
  </Tabela>
  <p class="apoio pe">{plural(bons.length, 'recibo vale', 'recibos valem')}, {reais(soma).replace('-', '\u2212 ')}</p>
{:else}
  <div class="nada surge">{#if acha || ver !== 'todos'}<p>Nada com esse filtro.</p><button class="bt" onclick={() => { acha = ''; ver = 'todos'; }}>Limpar o filtro</button>
    {:else}<p>Nenhum recibo de {mesFalado(mes, sessao.hoje)}. Ele nasce do pagamento: no caixa, na visita ou na ficha do {pal.um}.</p><button class="bt" onclick={() => rota.vai('/caixa')}>Abrir o caixa</button>{/if}</div>
{/if}
{#if pop}{const x = $derived(pop)}<PopRecibo r={x.r} de={x.de} onfecha={() => (pop = null)} onmudou={f.busca} />{/if}

<style>
  .controle {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-bottom: 10px;
  }
  .controle > :global(*) {
    flex-shrink: 0;
  }
  .riscado .num {
    color: var(--tinta-3);
    text-decoration: line-through;
  }
  .pe {
    padding: 10px 2px;
  }
  .nada {
    display: grid;
    justify-items: start;
    gap: 12px;
    padding: 22px 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    color: var(--tinta-2);
  }
</style>
