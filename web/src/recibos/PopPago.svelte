<script lang="ts">
  import { reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio } from '../nucleo/tempo';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import DoPagamento from './DoPagamento.svelte';
  import type { Pago } from './tipos';

  /** Um pagamento e o papel dele. */
  const { p, titulo, caixa = false, de, onfecha }: { p: Pago; titulo: string; caixa?: boolean; de: Origem; onfecha: () => void } = $props();
</script>

<Pop {titulo} sub="{p.volta ? 'Devolvido' : 'Pago'} em {diaCheio(p.dia)}{p.paciente ? `, ${p.paciente.nome}` : ''}" {de} largura={380} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <p class="valor">{reais(p.valor)}</p>
      <DoPagamento {p} />
      {#if !p.volta && sessao.pode('VerFinanceiro')}{#await import('../notas/DaNota.svelte') then { default: DaNota }}<DaNota {p} />{/await}{/if}
      {#if caixa && sessao.pode('VerFinanceiro')}<button class="bt link" onclick={() => { fecha(); rota.vai(`/caixa?mes=${p.dia.slice(0, 7)}&dia=${p.dia}`); }}>Ver no caixa deste dia</button>{/if}
    </div>
  {/snippet}
</Pop>
