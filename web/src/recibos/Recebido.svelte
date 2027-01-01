<script lang="ts">
  import { onMount } from 'svelte';
  import type { Retorno } from '../agenda/retorno';
  import { passos } from '../desfazer/passos.svelte';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { ehErro, le } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto } from '../nucleo/tempo';
  import DoPagamento from './DoPagamento.svelte';
  import type { Caiu } from '../pix/chave';
  import type { Pago } from './tipos';

  /** O dinheiro acabou de entrar: o recibo fica a um toque, enquanto a pessoa ainda está na frente. */
  const { p, diz, fecha }: { p: Pago; diz: string; fecha: () => void } = $props();
  /** Pagou e vai embora: é a hora de marcar a volta. Se quem atendeu pediu retorno, o dia pedido já vai junto. */
  const marca = $derived(sessao.pode('EditarAgenda') && p.paciente);
  let volta = $state.raw<Retorno | null>(null);
  onMount(() => {
    const q = p.paciente?.id;
    if (marca && sessao.tem('retorno_no_prazo')) void le<{ itens: Retorno[] }>('/agenda/retornos').then((r) => (volta = r.itens.find((x) => x.paciente.id === q) ?? null), () => {});
  });
  /** O recebimento voltou atrás, por aqui ou por outra pessoa: nem a frase nem o recibo valem mais. Refazer traz os dois. */
  let desfeito = $state(false);
  $effect(() => {
    const id = p.id;
    const olha = (): void => void le<Caiu>(`/caixa/${id}/caiu`).then((x) => (desfeito = !x.entrou), (e: unknown) => (desfeito = ehErro(e, 'nao_encontrado') || desfeito));
    const [solta, cala] = [passos.aoVoltar(olha), vigia(['caixa'], olha)];
    return () => [solta, cala].forEach((f) => f());
  });
  function vai(): void {
    const [r, quem] = [volta, p.paciente];
    fecha();
    setTimeout(() => {
      if (r) return void import('../agenda/retorno').then((m) => m.marcaRetorno(r));
      pedidos.marcar = { paciente: quem };
      rota.vai('/agenda');
    }, 150);
  }
</script>

<div class="pilha sobe">
  {#if desfeito}<p class="ok volta" role="status"><span><b>Recebimento desfeito</b><small>{p.credito ? `${reais(p.valor)} voltaram para o crédito.` : `${reais(p.valor)} saíram do caixa.`} A conta está em aberto de novo.</small></span></p>
  {:else}
    <p class="ok" role="status"><span><b>{reais(p.valor)} {p.credito ? 'pagos com o crédito' : 'recebidos'}</b><small>{diz}</small></span></p>
    <DoPagamento {p} forte />
  {/if}
  {#if marca && !desfeito}<button class="bt todo" onclick={vai}>{volta ? `Marcar o retorno, até ${diaCurto(volta.retorno_em)}` : 'Marcar a próxima vez'}</button>{/if}
  <button class="bt todo" onclick={fecha}>Pronto</button>
</div>

<style>
  .ok {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--feito-suave);
    color: var(--feito);
  }
  .volta {
    background: var(--bandeja);
    color: var(--tinta);
  }
  b {
    display: block;
    font-size: 16px;
    font-weight: 600;
  }
</style>
