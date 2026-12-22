<script lang="ts">
  import { nomeMes } from '../dinheiro/mes';
  import type { Repasses } from '../dinheiro/tipos';
  import Tubo from '../dinheiro/Tubo.svelte';
  import { ehErro, pede } from '../nucleo/api';
  import { festa } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { ultimoDia } from '../dinheiro/mes';
  /** Fecha exatamente o total que a pessoa está vendo. Se mudou no caminho, o servidor recusa e a tela mostra o novo. */
  const { d, de, onfecha, onmudou }: { d: Repasses; de: Origem; onfecha: () => void; onmudou: () => void | Promise<void> } = $props();
  const mes = $derived(nomeMes(d.mes));
  const cedo = $derived(ultimoDia(d.mes) > sessao.hoje);
  const paga = $derived(d.itens.filter((r) => r.a_receber > 0));
  const deve = $derived(d.itens.filter((r) => r.a_receber < 0));
  const preso = $derived(d.itens.reduce((s, r) => s + r.retido, 0));
  const maior = $derived(Math.max(1, ...paga.map((r) => r.a_receber)));
  let conferi = $state(false);
  let mudou = $state(false);
  async function vai(fecha: () => void, pin: string): Promise<void> {
    try {
      await pede<Repasses>('POST', '/repasses/fechar', { mes: d.mes, pin, conferido: d.total });
    } catch (e) {
      if (ehErro(e, 'total_mudou')) {
        conferi = false;
        mudou = true;
      }
      if (ehErro(e, 'total_mudou', 'sem_regra', 'mes_fechado')) void onmudou();
      throw e;
    }
    fecha();
    void onmudou();
    festa.mostra(`${mes[0]!.toUpperCase()}${mes.slice(1)} fechado`, `${reais(d.total)} para ${plural(paga.length, 'pessoa', 'pessoas')}, já previstos no caixa`);
  }
</script>

<Pop titulo="Fechar {mes}" sub="Depois de fechado, este mês não muda. O que faltar vira ajuste no próximo." tipo="centro" largura={460} {de} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <ul>{#each paga as r, i (r.profissional.id)}<li class="sobe" style:--i={i}><span class="linha larga"><b>{r.profissional.nome}</b><b>{reais(r.a_receber)}</b></span><Tubo p={r.a_receber / maior} alto={8} /></li>{/each}
        {#each deve as r (r.profissional.id)}<li class="linha larga"><span><b>{r.profissional.nome}</b><small>fica devendo, passa para o mês seguinte</small></span><b>{reais(r.a_receber)}</b></li>{/each}</ul>
      <p class="total linha larga"><span>Total a repassar</span><strong>{reais(d.total)}</strong></p>
      {#if cedo}<p class="aviso">{mes[0]!.toUpperCase()}{mes.slice(1)} ainda não acabou. O que for atendido depois de fechar conta no próximo mês.</p>{/if}
      {#if preso}<p class="apoio">{reais(preso)} ficam de fora agora e contam no mês em que o dinheiro entrar.</p>{/if}
      {#if mudou && !conferi}<p class="aviso" role="alert">O total mudou enquanto você conferia. Este já é o novo.</p>{/if}
      <label class="confere"><input type="checkbox" data-foco bind:checked={conferi} />Conferi, o total é {reais(d.total)}</label>
      <Pin acao="Fechar {mes}" pronto={conferi} onassina={(p) => vai(fecha, p)} />
    </div>
  {/snippet}
</Pop>

<style>
  ul {
    display: grid;
    gap: 14px;
  }
  li:not(.linha) {
    display: grid;
    gap: 6px;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .total {
    padding-top: 12px;
    border-top: 1.5px solid var(--tinta);
  }
  strong {
    font-size: 22px;
    font-weight: 600;
    letter-spacing: -0.03em;
  }
  .aviso {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    font-size: 13px;
  }
  .confere {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: var(--alvo-g);
    font-weight: 600;
    cursor: pointer;
  }
  .confere input {
    width: 24px;
    height: 24px;
    accent-color: var(--tinta);
  }
</style>
