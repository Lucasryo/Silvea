<script lang="ts">
  import { onMount } from 'svelte';
  import type { Retorno } from '../agenda/retorno';
  import { le } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto } from '../nucleo/tempo';
  import DoPagamento from './DoPagamento.svelte';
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
  <p class="ok" role="status"><span><b>{reais(p.valor)} recebidos</b><small>{diz}</small></span></p>
  <DoPagamento {p} forte />
  {#if marca}<button class="bt todo" onclick={vai}>{volta ? `Marcar o retorno, até ${diaCurto(volta.retorno_em)}` : 'Marcar a próxima vez'}</button>{/if}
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
  b {
    display: block;
    font-size: 16px;
    font-weight: 600;
  }
</style>
