<script lang="ts">
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Numeros from '../relatorios/Numeros.svelte';
  import ODia from '../relatorios/ODia.svelte';
  import Opinioes from '../relatorios/Opinioes.svelte';

  /** Três jeitos de olhar os números: o dia fechado, a pergunta de cada um e o que o paciente achou. */
  type Aba = 'dia' | 'numeros' | 'opiniao';
  const abas: { v: Aba; t: string }[] = [
    ...(sessao.pode('VerIndicadores') || sessao.pode('VerFinanceiro') ? [{ v: 'dia' as const, t: 'O dia' }] : []),
    ...(['VerIndicadores', 'VerFinanceiro', 'VerFichaPaciente', 'VerAuditoria'] as const).some((p) => sessao.pode(p)) ? [{ v: 'numeros' as const, t: 'Relatórios' }] : [],
    ...(sessao.pode('VerIndicadores') || sessao.eu?.usuario.profissional_id ? [{ v: 'opiniao' as const, t: 'Opinião' }] : []),
  ];
  const pedida = $derived<Aba>(rota.pedacos[1] === 'dia' ? 'dia' : rota.pedacos[1] === 'opiniao' && !rota.parametros.has('de') ? 'opiniao' : rota.pedacos[1] ? 'numeros' : (abas[0]?.v ?? 'numeros'));
  const aba = $derived(abas.some((a) => a.v === pedida) ? pedida : (abas[0]?.v ?? 'numeros'));
</script>

<div class="pagina">
  {#if abas.length > 1}<div class="abas sem-papel"><Segmento nome="O que ver" opcoes={abas} valor={aba} onmuda={(v) => rota.vai(`/relatorios/${v === 'numeros' ? 'lista' : v}`)} /></div>{/if}
  {#if aba === 'dia'}<ODia />{:else if aba === 'opiniao'}<Opinioes />{:else}<Numeros />{/if}
</div>

<style>
  .pagina {
    display: grid;
    gap: 20px;
    align-content: start;
    grid-template-columns: minmax(0, 1fr);
  }
  .abas {
    display: flex;
  }
  @media print {
    .pagina {
      padding: 0;
    }
  }
</style>
