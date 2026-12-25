<script lang="ts">
  /** Liga e desliga. A cor enche a chave como líquido. */
  interface Props { nome: string; on: boolean; espera?: boolean; onmuda: (e: MouseEvent) => void }
  const { nome, on, espera = false, onmuda }: Props = $props();
</script>

<button type="button" role="switch" aria-checked={on} aria-label={nome} aria-busy={espera} onclick={onmuda}><span class="trilho"><i></i><b></b></span></button>

<style>
  button {
    display: grid;
    place-items: center;
    flex: none;
    width: 48px;
    height: var(--alvo);
    border-radius: var(--r);
  }
  .trilho {
    position: relative;
    width: 38px;
    height: 22px;
    border-radius: 999px;
    background: var(--tinta-3);
    overflow: hidden;
  }
  i {
    position: absolute;
    inset: 0;
    border-radius: 999px;
    background: var(--cor);
    transform: translateX(-101%);
    transition: transform 320ms var(--curva);
  }
  b {
    position: absolute;
    left: 3px;
    top: 3px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--papel);
    transition: transform 320ms var(--curva);
  }
  [aria-checked='true'] i {
    transform: none;
  }
  [aria-checked='true'] b {
    transform: translateX(16px);
  }
  [aria-busy='true'] {
    opacity: 0.6;
  }
</style>
