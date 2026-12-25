<script lang="ts">
  /** Tubo que enche. O valor está sempre escrito ao lado: aqui é só o olhar. `marca` é o traço de comparação. */
  interface Props { p: number; de?: number; marca?: number | null; cor?: string; alto?: number; em?: boolean }
  const { p, de = 0, marca = null, cor = 'var(--cor)', alto = 10, em = false }: Props = $props();
  const pc = (v: number): number => Math.max(0, Math.min(1, v || 0)) * 100;
</script>

<span class={['tubo', { em }]} style:--alto="{alto}px" aria-hidden="true">
  <span class="agua">
    {#if em}<i style:background={cor} style:transform="translateY({100 - pc(p)}%)"></i>
    {:else}<i style:background={cor} style:left="{pc(de)}%" style:width="{pc(Math.min(p, 1 - de))}%"></i>{/if}
  </span>
  {#if marca !== null}<b style:left={em ? null : `${pc(marca)}%`} style:bottom={em ? `${pc(marca)}%` : null}></b>{/if}
</span>

<style>
  .tubo {
    position: relative;
    display: block;
    height: var(--alto);
  }
  .em {
    width: 40px;
    height: 74px;
  }
  .agua {
    position: absolute;
    inset: 0;
    overflow: hidden;
    border-radius: 4px;
    background: var(--linha);
  }
  .em .agua {
    border-radius: var(--r);
  }
  i {
    position: absolute;
    top: 0;
    height: 100%;
    border-radius: 4px;
    transform-origin: left;
    animation: enche 900ms var(--curva) backwards;
  }
  .em i {
    inset: 0;
    border-radius: var(--r) var(--r) 0 0;
    animation-name: sobe-agua;
    transition: transform 520ms var(--curva);
  }
  b {
    position: absolute;
    top: -3px;
    bottom: -3px;
    width: 4px;
    margin-left: -2px;
    border: 1px solid var(--papel);
    background: var(--tinta);
  }
  .em b {
    top: auto;
    left: -4px;
    right: -4px;
    width: auto;
    height: 4px;
    margin: 0 0 -2px;
  }
  @keyframes enche {
    from {
      transform: scaleX(0);
    }
  }
  @keyframes sobe-agua {
    from {
      transform: translateY(100%);
    }
  }
</style>
