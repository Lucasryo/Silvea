<script lang="ts">
  /** Puxar um número e ver a conta responder: o rótulo, o valor em palavras e a barra, com a parte puxada em âmbar. */
  let { v = $bindable(), min, max, passo = 1, rotulo, diz, fala, foco = false }: { v: number; min: number; max: number; passo?: number; rotulo: string; diz: string; fala?: string; foco?: boolean } = $props();
</script>

<label><span>{rotulo} <b>{diz}</b></span><input type="range" {min} {max} step={passo} bind:value={v} aria-valuetext={fala ?? diz} data-foco={foco || undefined} style:--p="{((v - min) * 100) / Math.max(1, max - min)}%" /></label>

<style>
  span {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    font-size: 13px;
  }
  input {
    width: 100%;
    height: var(--alvo);
    margin: 0;
    appearance: none;
    background: none;
    cursor: pointer;
  }
  input::-webkit-slider-runnable-track {
    height: 6px;
    border-radius: 3px;
    background: linear-gradient(90deg, var(--cor) var(--p), var(--linha-forte) var(--p));
  }
  input::-moz-range-track {
    height: 6px;
    border-radius: 3px;
    background: linear-gradient(90deg, var(--cor) var(--p), var(--linha-forte) var(--p));
  }
  input::-webkit-slider-thumb {
    appearance: none;
    width: 22px;
    height: 22px;
    margin-top: -8px;
    border: 3px solid var(--cor);
    border-radius: 50%;
    background: var(--papel);
    box-shadow: 0 1px 5px rgb(20 20 22 / 0.18);
  }
  input::-moz-range-thumb {
    width: 16px;
    height: 16px;
    border: 3px solid var(--cor);
    border-radius: 50%;
    background: var(--papel);
  }
</style>
