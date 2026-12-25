<script lang="ts">
  /** A régua de arrastar da peça: escore, corte e dor usam a mesma. */
  interface Props { nome: string; diz?: string | undefined; min: number; max: number; passo?: number; valor: number; vazia?: boolean; parada?: boolean; onvive: (n: number) => void; onpronto?: (n: number) => void }
  const { nome, diz, min, max, passo = 1, valor, vazia = false, parada = false, onvive, onpronto }: Props = $props();
  const n = (e: Event & { currentTarget: HTMLInputElement }): number => Number(e.currentTarget.value);
</script>

<input type="range" {min} {max} step={passo} class={{ vazia }} aria-label={nome} aria-valuetext={diz} disabled={parada} value={valor} style:--v="{((valor - min) / (max - min)) * 100}%" oninput={(e) => onvive(n(e))} onchange={(e) => onpronto?.(n(e))} onclick={(e) => { if (vazia) onpronto?.(n(e)); }} />

<style>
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
    background: linear-gradient(90deg, var(--cor) var(--v), var(--linha-forte) var(--v));
  }
  input::-moz-range-track {
    height: 6px;
    border-radius: 3px;
    background: linear-gradient(90deg, var(--cor) var(--v), var(--linha-forte) var(--v));
  }
  input::-webkit-slider-thumb {
    appearance: none;
    width: 22px;
    height: 22px;
    margin-top: -8px;
    border: 2px solid var(--cor);
    border-radius: 50%;
    background: var(--papel);
    box-shadow: var(--sombra-p);
  }
  input::-moz-range-thumb {
    width: 18px;
    height: 18px;
    border: 2px solid var(--cor);
    border-radius: 50%;
    background: var(--papel);
  }
  .vazia::-webkit-slider-runnable-track {
    background: var(--linha-forte);
  }
  .vazia::-moz-range-track {
    background: var(--linha-forte);
  }
  .vazia::-webkit-slider-thumb {
    border-color: var(--tinta-3);
  }
</style>
