<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { PlanoParaAssinar } from './assinatura';

  /** Os planos em linhas, para assinar e para mudar. O que não cabe diz por quê e não se escolhe. */
  interface Props { planos: PlanoParaAssinar[]; valor: string | null; nome: string; preso?: boolean; cabe: (p: PlanoParaAssinar) => boolean; diz: (p: PlanoParaAssinar) => string; preco: Snippet<[PlanoParaAssinar]>; onmuda: (p: PlanoParaAssinar) => void }
  const { planos, valor, nome, preso = false, cabe, diz, preco, onmuda }: Props = $props();
</script>

<fieldset disabled={preso}>
  <legend class="so-leitor">Plano</legend>
  {#each planos as p (p.id)}
    <label class={{ fora: !cabe(p) }}><input type="radio" name={nome} value={p.id} checked={p.id === valor} disabled={!cabe(p)} onchange={() => onmuda(p)} /><span class="cresce"><b>{p.nome}</b><small>{diz(p)}</small></span><em>{@render preco(p)}{' '}<small>por mês</small></em></label>
  {/each}
</fieldset>

<style>
  fieldset {
    padding: 0;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  label {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 58px;
    padding: 9px 16px;
    cursor: pointer;
    transition: background-color 180ms;
  }
  label + label {
    border-top: 1px solid var(--linha);
  }
  label:hover:not(.fora) {
    background: var(--nevoa);
  }
  label:has(:checked) {
    background: var(--suave);
  }
  label:has(:focus-visible) {
    outline: 2px solid var(--tinta);
    outline-offset: -3px;
    border-radius: var(--r-g);
  }
  .fora {
    color: var(--tinta-2);
    cursor: default;
  }
  input {
    width: 17px;
    height: 17px;
    flex: none;
    margin: 0;
    appearance: none;
    border: 1.5px solid var(--tinta-3);
    border-radius: 50%;
    background: var(--papel);
    outline: none;
    transition: border 160ms var(--curva);
  }
  input:checked {
    border: 5.5px solid var(--cor);
  }
  input:disabled {
    border-color: var(--linha-forte);
  }
  b,
  label small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
  }
  em small {
    display: inline;
  }
  em {
    font-style: normal;
    font-weight: 600;
    text-align: right;
  }
  .fora em {
    font-weight: 400;
  }
  @media (max-width: 480px) {
    em small {
      display: block;
    }
  }
</style>
