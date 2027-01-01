<script lang="ts">
  import { vigia } from '../dinheiro/fonte.svelte';
  import { le } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { avisa, type AvisoSaude } from './saude';

  /** Quem recebe no CPF vê aqui o que ainda falta lançar na Receita. Com CNPJ, nada aparece. */
  let a = $state.raw<AvisoSaude | null>(null);
  let pop = $state.raw<Origem | null>(null);
  const diz = $derived(avisa(a));
  // Quem chama pode estar no meio de outra coisa: se não der para saber, a linha só não aparece.
  const busca = (): void => void le<AvisoSaude>('/receita-saude/aviso').then((x) => (a = x), () => {});
  $effect(() => {
    if (!sessao.pode('VerFinanceiro')) return;
    busca();
    return vigia(['caixa', 'recibo', 'receita_saude', 'paciente'], busca);
  });
</script>

{#if diz}<button type="button" class="da-receita surge" onclick={(e) => (pop = origemDe(e))}><span class="cresce"><b>{diz.t}</b><small>{diz.diz}</small></span><span class="ver">Ver</span></button>{/if}
{#if pop}{const de = $derived(pop)}{#await import('./PopSaude.svelte') then { default: PopSaude }}<PopSaude {de} onfecha={() => (pop = null)} onmudou={busca} />{/await}{/if}

<style>
  .da-receita {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 52px;
    padding: 8px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: var(--papel);
    text-align: left;
    transition: background 160ms, border-color 160ms;
  }
  .da-receita:hover {
    border-color: var(--linha-forte);
    background: var(--nevoa);
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .ver {
    font-weight: 550;
  }
</style>
