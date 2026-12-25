<script lang="ts">
  import { avisos } from '../nucleo/avisos.svelte';
  /** O que aparece uma vez só, ou se copia inteiro. Tocar no texto seleciona tudo. */
  interface Props { nome: string; valor: string; nota?: string; foco?: boolean; /** Pode voltar e copiar outra vez: sem o destaque de coisa que vai sumir. */ fica?: boolean }
  const { nome, valor, nota = '', foco = false, fica = false }: Props = $props();
  let copiou = $state(false);
  const copia = (): Promise<void> => navigator.clipboard.writeText(valor).then(() => { copiou = true; }, () => avisos.ruim('O navegador não deixou copiar. Selecione o texto e copie.'));
</script>

<div class={['caixa', 'surge', { fica }]}>
  <span class="nome">{nome}</span>
  <div class="linha"><textarea readonly rows={valor.length > 48 ? 2 : 1} aria-label={nome} onfocus={(e) => e.currentTarget.select()}>{valor}</textarea><button type="button" class={['bt', { tinta: !copiou && (!fica || foco) }]} data-foco={foco || undefined} onclick={copia}>{copiou ? 'Copiado' : 'Copiar'}</button></div>
  {#if nota}<p>{nota}</p>{/if}
</div>

<style>
  .caixa {
    padding: 12px 14px;
    border: 1px solid var(--cor);
    border-radius: var(--r);
    background: var(--suave);
  }
  .fica {
    border-color: var(--linha);
    background: var(--papel);
  }
  .nome {
    font-weight: 600;
  }
  .linha {
    align-items: flex-start;
    margin-top: 8px;
  }
  textarea {
    flex: 1;
    min-width: 0;
    padding: 8px 10px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-p);
    background: var(--papel);
    font: 13px/1.5 ui-monospace, 'SF Mono', Menlo, monospace;
    overflow-wrap: anywhere;
    resize: none;
    field-sizing: content;
  }
  p {
    margin-top: 8px;
    color: var(--tinta-2);
    font-size: 13px;
  }
</style>
