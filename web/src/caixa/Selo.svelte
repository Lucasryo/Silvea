<script lang="ts">
  import type { Lancamento } from '../dinheiro/tipos';
  import { sessao } from '../nucleo/sessao.svelte';
  import { somaDias } from '../nucleo/tempo';
  /** Em que pé está, em palavra. Mudou, acende. */
  const { l }: { l: Pick<Lancamento, 'situacao' | 'tipo' | 'dia'> } = $props();
  const s = $derived<[string, string]>(
    l.situacao === 'cancelado' ? ['Cancelado', '']
    : l.situacao === 'confirmado' ? (l.tipo === 'entrada' ? ['Entrou', 'feito'] : ['Saiu', 'feito'])
    : l.dia < sessao.hoje ? ['Atrasado', 'atencao'] : l.dia === sessao.hoje ? ['Vence hoje', 'cor'] : l.dia === somaDias(sessao.hoje, 1) ? ['Vence amanhã', ''] : ['Previsto', ''],
  );
</script>

{#key s[0]}<span class="etiqueta {s[1]}">{s[0]}</span>{/key}

<style>
  .etiqueta {
    animation: surge 260ms ease-out;
  }
</style>
