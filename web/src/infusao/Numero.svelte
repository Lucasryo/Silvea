<script lang="ts">
  import Icone from '../pecas/Icone.svelte';
  /** Menos, número digitável, mais. */
  interface Props { nome: string; id?: string; valor: number | null; passo: number; max: number; onmuda: (v: number | null) => void }
  const { nome, id, valor, passo, max, onmuda }: Props = $props();
  const vai = (d: number): void => onmuda(Math.max(passo, Math.min(max, (valor ?? 0) + d)));
</script>

<div class="campo">
  <label for={id}>{nome}</label>
  <div class="num">
    <button aria-label="{nome}: menos {passo}" disabled={!valor || valor <= passo} onclick={() => vai(-passo)}><Icone nome="menos" /></button>
    <input {id} inputmode="numeric" autocomplete="off" value={valor ?? ''} oninput={(e) => { const n = Number(e.currentTarget.value.replace(/\D/g, '').slice(0, 4)); e.currentTarget.value = n ? String(Math.min(max, n)) : ''; onmuda(n ? Math.min(max, n) : null); }} />
    <button aria-label="{nome}: mais {passo}" onclick={() => vai(passo)}><Icone nome="mais" /></button>
  </div>
</div>

<style>
  .num {
    display: flex;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: var(--papel);
  }
  .num:focus-within {
    border-color: var(--cor);
    box-shadow: 0 0 0 1px var(--cor);
  }
  button {
    display: grid;
    place-items: center;
    width: var(--alvo);
    height: var(--alvo);
    flex: none;
  }
  button:disabled {
    color: var(--fio-3, #9b9da1);
  }
  .campo {
    min-width: 0;
  }
  input {
    flex: 1 1 0;
    width: 0;
    min-width: 0;
    border: 0;
    outline: 0;
    background: none;
    text-align: center;
    font-size: max(var(--campo), 15px);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
</style>
