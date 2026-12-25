<script lang="ts">
  import { faixa } from './regra';
  /** A chance de fechar, no olhar e em número. Tocar mostra por quê. */
  const { v, onabre }: { v: number; onabre: (e: MouseEvent) => void } = $props();
  const f = $derived(faixa(v));
</script>

<button class={['dedo', f.tom]} title={f.t} aria-label="Chance de fechar: {v}%. {f.t}. Ver por quê" onclick={onabre}><i aria-hidden="true"><b style:transform="scaleX({v / 100})"></b></i>{v}%</button>

<style>
  button {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    min-height: 26px;
    padding: 0 4px;
    margin: 0 -4px;
    border-radius: 6px;
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 550;
  }
  button:hover {
    background: var(--bandeja);
    color: var(--tinta);
  }
  i {
    width: 34px;
    height: 5px;
    border-radius: 3px;
    background: var(--linha);
    overflow: hidden;
  }
  b {
    display: block;
    height: 100%;
    border-radius: 3px;
    background: var(--cor);
    transform-origin: left;
    transition: transform 520ms var(--curva);
  }
  .meia b {
    background: color-mix(in srgb, var(--cor) 55%, var(--papel));
  }
  .baixa b {
    background: var(--tinta-3);
  }
</style>
