<script lang="ts">
  import { le, recado } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { guardaNoAparelho } from '../nucleo/envio';
  import { ficouFora, type Arquivo, type ArquivoPronto } from './saude';

  /** O arquivo que o Carnê-Leão importa: vários recibos de uma vez, no formato do manual da Receita. */
  const { todos, onbaixou }: { todos: Arquivo[]; onbaixou: (a: ArquivoPronto) => void } = $props();
  const varios = $derived(new Set(todos.map((a) => a.profissional_id)).size > 1);
  let pronto = $state.raw<ArquivoPronto | null>(null);
  let indo = $state(false);
  let erro = $state('');
  async function baixa(a: Arquivo): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      const r = await le<ArquivoPronto>(`/receita-saude/arquivo?ano=${a.ano}&profissional_id=${a.profissional_id}`);
      pronto = r;
      if (!r.quantos) return;
      guardaNoAparelho(new Blob([r.texto], { type: 'text/csv' }), r.nome);
      onbaixou(r);
    } catch (e) {
      erro = recado(e);
    } finally {
      indo = false;
    }
  }
</script>

{#if todos.length || pronto}
  <section aria-label="Arquivo para importar">
    {#if todos.length}<p><b>Importar de uma vez</b><small>Um arquivo por ano{varios ? ' e por quem atendeu' : ''}, com o que já tem CPF, até mil recibos de cada vez.</small></p>{/if}
    {#each todos as a (a.ano + a.profissional_id)}
      <div class="linha"><span class="cresce">{a.ano}{varios && a.profissional ? `, ${a.profissional}` : ''}<small>{a.quantos} por lançar</small></span><button type="button" class="bt" disabled={indo} aria-label="Baixar o arquivo de {a.ano}{varios && a.profissional ? `, ${a.profissional}` : ''}" onclick={() => baixa(a)}>Baixar</button></div>
    {/each}
    {#if pronto}
      <div class="sobe" role="status">
        {#if pronto.quantos}<p>No e-CAC, abra o Carnê-Leão, Escrituração, Importar Escrituração. {pronto.quantos === 1 ? 'O recibo do arquivo, de' : `Os ${pronto.quantos} do arquivo, somando`} {reais(pronto.soma)}, já {pronto.quantos === 1 ? 'está marcado' : 'estão marcados'} na lista: depois de importar, toque em Marcar.</p>{/if}
        {#if ficouFora(pronto)}<p class="nota">Ficou de fora: {ficouFora(pronto)}.</p>{/if}
      </div>
    {/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    <p class="miudo">Segue o manual 2.1 da Receita e ainda não foi provado lá: toque em Analisar Arquivo antes de importar. Quem tem mais de um registro no conselho lança pelo aplicativo.</p>
  </section>
{/if}

<style>
  section {
    display: grid;
    gap: 8px;
    padding: 12px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
  }
  .linha {
    gap: 12px;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .nota {
    margin-top: 4px;
    color: var(--atencao);
    font-size: 13px;
  }
</style>
