<script lang="ts">
  import { vigia } from '../dinheiro/fonte.svelte';
  import { le } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Id } from '../nucleo/tipos';
  import { origemDe } from '../pecas/lugar';
  import { contas, type Balcao, type Conta } from '../pix/chave';

  /** Quem abre a ficha para marcar já vê o que a pessoa tem a pagar agora. Parcela que ainda vai vencer fica em Dinheiro. */
  const { id, nome }: { id: Id; nome: string } = $props();
  let l = $state.raw<Conta[]>([]);
  $effect(() => {
    const de = id;
    let vale = true;
    l = [];
    const busca = (): void =>
      void le<Balcao>(`/balcao/paciente/${de}`).then((b) => void (vale && (l = contas(b).filter((c) => !c.aberta || c.aberta.vence_em <= sessao.hoje))), () => {});
    busca();
    const para = vigia(['caixa', 'orcamento', 'producao'], busca);
    return () => {
      vale = false;
      para();
    };
  });
  const soma = $derived(l.reduce((s, c) => s + c.valor, 0));
</script>

{#if l.length}
  <section class="sobe">
    <h2>Falta receber</h2>
    <div class="linha">
      <p class="cresce"><b>{reais(soma)}</b><small>{l.length === 1 ? [l[0]!.nome, l[0]!.diz].filter(Boolean).join(', ') : `${l.length} contas`}</small></p>
      <button class="bt" onclick={(e) => (pedidos.receber = { id, nome, so: true, de: origemDe(e) })}>Receber</button>
    </div>
  </section>
{/if}

<style>
  h2 {
    margin-bottom: 4px;
    color: var(--tinta-3);
    font-size: 12.5px;
    font-weight: 550;
    letter-spacing: 0;
  }
  b {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
</style>
