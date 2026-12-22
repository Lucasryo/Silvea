<script lang="ts">
  import { reais } from '../nucleo/dinheiro';
  import Icone from '../pecas/Icone.svelte';
  import DoPagamento from './DoPagamento.svelte';
  import type { Pago } from './tipos';

  /** O dinheiro acabou de entrar: o recibo fica a um toque, enquanto a pessoa ainda está na frente. */
  const { p, diz, fecha }: { p: Pago; diz: string; fecha: () => void } = $props();
</script>

<div class="pilha sobe">
  <p class="ok" role="status"><Icone nome="certo" t={22} /><span><b>{reais(p.valor)} recebidos</b><small>{diz}</small></span></p>
  <DoPagamento {p} forte />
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
