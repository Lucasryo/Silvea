<script lang="ts">
  import { untrack } from 'svelte';
  import { naFala } from '../areas/palavras.svelte';
  import { acertos, type Pasta } from '../contador/regra';
  import { mesFalado } from '../dinheiro/mes';
  import PorQue from '../dinheiro/PorQue.svelte';
  import { ehErro, pede } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta } from '../nucleo/tempo';
  import type { Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { semRepasse } from '../repasses/sozinho';
  import { quandoFoi, quemFechou, type CaixaDoMes } from './mes';

  /** Fecha exatamente a sobra que a pessoa está vendo, ou reabre com o motivo. Se mudou no caminho, mostra a nova. */
  const { d, de, onfecha, onmudou }: { d: CaixaDoMes; de: Origem; onfecha: () => void; onmudou: () => void | Promise<void> } = $props();
  const abre = untrack(() => Boolean(d.fechado));
  const mes = $derived(mesFalado(d.mes, sessao.hoje));
  let so = $state(false);
  void semRepasse().then((x) => (so = x));
  const falta = $derived(acertos({ mes: d.mes, falta: d.falta } as Pasta, so));
  const volta = $derived(d.reabertos[0]);
  let motivo = $state('');
  let mudou = $state(false);
  const diz = (v: number): string => (v < 0 ? `falta de ${reais(-v)}` : `sobra de ${reais(v)}`);
  async function vai(fecha: () => void, pin: string): Promise<void> {
    mudou = false;
    try {
      await pede<CaixaDoMes>('POST', abre ? '/caixa/mes/reabrir' : '/caixa/mes/fechar', { mes: d.mes, pin, ...(abre ? { motivo: motivo.trim() } : { conferido: d.sobra }) });
    } catch (e) {
      if (ehErro(e, 'total_mudou')) mudou = true;
      if (ehErro(e, 'total_mudou', 'caixa_fechado', 'mes_aberto')) void onmudou();
      throw e;
    }
    fecha();
    void onmudou();
    if (abre) avisos.mostra(`${alta(mes)} está aberto de novo. Feche quando terminar de acertar`);
    else festa.mostra(`${alta(mes)} fechado`, 'Os números e a pasta do contador ficam como estão');
  }
</script>

{#snippet miolo(fecha: () => void)}
  <div class="pilha">
    {#if abre}
      {#if d.fechado}<p class="apoio">{quemFechou(d.fechado, sessao.fuso)}.</p>{/if}
      <p class="aviso">Se a pasta do contador já foi, mande a nova depois de fechar outra vez. Os números dela podem mudar.</p>
      <PorQue motivos={['Faltou um lançamento', 'Forma ou taxa errada', 'O contador pediu']} bind:valor={motivo} />
      {#if motivo.trim().length < 3}<p class="miudo" role="status">Diga por que o mês volta a abrir.</p>{/if}
      <Pin acao="Reabrir {mes}" pronto={motivo.trim().length >= 3} onassina={(p) => vai(fecha, p)} />
    {:else}
      <dl>
        <div><dt>Entrou</dt><dd>{reais(d.entrou)}</dd></div>
        <div><dt>Saiu</dt><dd>{reais(d.saiu)}</dd></div>
        {#if d.taxas}<div><dt>Taxas de cartão</dt><dd>{reais(d.taxas)}</dd></div>{/if}
        <div class="total"><dt>{d.sobra < 0 ? 'Faltou' : 'Sobrou'}</dt><dd>{reais(Math.abs(d.sobra))}</dd></div>
      </dl>
      {#if falta.length}
        <section aria-label="Antes de fechar"><h3>Antes de fechar</h3>
          <ul>{#each falta as x (x.t)}<li><span class="cresce"><b>{x.t}</b><small>{naFala(x.diz, 'dono')}</small></span>{#if !x.href.startsWith('/caixa')}<button class="bt" aria-label="{x.acao}: {x.t}" onclick={() => { fecha(); rota.vai(x.href); }}>{x.acao}</button>{/if}</li>{/each}</ul>
          <p class="miudo">Nada disso impede de fechar.</p></section>
      {/if}
      {#if volta}<p class="apoio">Reaberto em {quandoFoi(volta.em, sessao.fuso)}{volta.por ? ` por ${volta.por}` : ''}: {volta.motivo}.</p>{/if}
      <p class="apoio">Depois de fechar, cancelar ou devolver um pagamento deste mês sai no mês aberto. Para mudar o próprio mês, reabra com PIN e motivo.</p>
      {#if mudou}<p class="aviso" role="alert">O total mudou enquanto você conferia. Este já é o novo.</p>{/if}
      <Pin acao="Conferi, fechar com {diz(d.sobra)}" foco onassina={(p) => vai(fecha, p)} />
    {/if}
  </div>
{/snippet}

{#if abre}<Pop titulo="Reabrir {mes}?" tipo="centro" largura={440} {de} {onfecha}>{#snippet children(fecha)}{@render miolo(fecha)}{/snippet}</Pop>
{:else}<Pop capa="soma" titulo="Fechar {mes}" sub="Os números e a pasta do contador deixam de mudar" tipo="centro" largura={460} {de} {onfecha}>{#snippet children(fecha)}{@render miolo(fecha)}{/snippet}</Pop>{/if}

<style>
  dl > div,
  li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    min-height: 36px;
  }
  dt {
    color: var(--tinta-2);
  }
  dd,
  b {
    font-weight: 600;
  }
  .total {
    margin-top: 6px;
    padding-top: 8px;
    border-top: 1.5px solid var(--tinta);
  }
  .total dd {
    font-size: 22px;
    letter-spacing: -0.03em;
  }
  h3 {
    margin-bottom: 2px;
    font-size: 13px;
  }
  li {
    min-height: 48px;
    border-top: 1px solid var(--linha);
  }
  li .bt {
    flex: none;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .aviso {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    font-size: 13px;
  }
</style>
