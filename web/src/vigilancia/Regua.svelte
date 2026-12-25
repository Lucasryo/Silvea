<script lang="ts">
  import { fora, grau, regua, type Faixa } from './dados';
  /** A faixa do aparelho e onde a temperatura está nela. A ponta anda enquanto o número é digitado. */
  interface Props { faixa: Faixa; valor?: number | null; minima?: number | null; maxima?: number | null; grande?: boolean }
  const { faixa, valor = null, minima = null, maxima = null, grande = false }: Props = $props();
  const extremo = $derived([valor, minima, maxima].filter((v) => v !== null).sort((a, b) => Math.abs(b - (faixa.de + faixa.ate) / 2) - Math.abs(a - (faixa.de + faixa.ate) / 2))[0] ?? null);
  const r = $derived(regua(faixa, extremo));
</script>

<div class={['regua', { grande }]} aria-hidden="true">
  <i class="faixa" style:left="{r.x(faixa.de)}%" style:width="{r.x(faixa.ate) - r.x(faixa.de)}%"></i>
  <span class="n" style:left="{r.x(faixa.de)}%">{grau(faixa.de)}</span><span class="n" style:left="{r.x(faixa.ate)}%">{grau(faixa.ate)}</span>
  {#if minima !== null && maxima !== null}<i class="varia" style:left="{r.x(minima)}%" style:width="{Math.max(0, r.x(maxima) - r.x(minima))}%"></i>{/if}
  {#if valor !== null}<i class={['ponta', { fora: fora(valor, faixa) }]} style:left="{r.x(valor)}%"></i>{/if}
</div>

<style>
  .regua {
    position: relative;
    height: 30px;
  }
  .regua::before {
    content: '';
    position: absolute;
    inset: 4px 0 auto;
    height: 8px;
    border-radius: 4px;
    background: var(--bandeja);
  }
  .faixa {
    position: absolute;
    top: 4px;
    height: 8px;
    background: var(--linha-forte);
    transition: left 280ms var(--curva), width 280ms var(--curva);
  }
  .n {
    position: absolute;
    top: 14px;
    translate: -50% 0;
    color: var(--tinta-2);
    font-size: 12px;
    transition: left 280ms var(--curva);
  }
  .varia {
    position: absolute;
    top: 7px;
    height: 2px;
    min-width: 2px;
    background: var(--tinta-2);
    transition: left 280ms var(--curva), width 280ms var(--curva);
  }
  .ponta {
    position: absolute;
    top: 0;
    width: 6px;
    height: 16px;
    border: 1.5px solid var(--papel);
    border-radius: 4px;
    background: var(--tinta);
    translate: -50% 0;
    transition: left 280ms var(--curva), background-color 160ms;
  }
  .ponta.fora {
    background: var(--critico);
  }
  .grande {
    height: 46px;
  }
  .grande::before,
  .grande .faixa {
    top: 6px;
    height: 16px;
    border-radius: 5px;
  }
  .grande .faixa {
    border-radius: 0;
  }
  .grande .n {
    top: 27px;
    font-size: 14px;
    font-weight: 550;
  }
  .grande .varia {
    top: 13px;
  }
  /* Aqui a ponta é o que está acontecendo agora: leva a cor da gota. */
  .grande .ponta {
    width: 11px;
    height: 28px;
    border-width: 2px;
    border-radius: 6px;
    background: var(--cor);
    box-shadow: 0 0 0 1.5px var(--tinta);
  }
  .grande .ponta.fora {
    background: var(--critico);
    box-shadow: none;
  }
</style>
