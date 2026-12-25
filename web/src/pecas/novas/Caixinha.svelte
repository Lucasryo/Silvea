<script lang="ts">
  /** Marcar uma linha. O alvo é a célula inteira, o desenho é pequeno. */
  const { nome, sim, meio = false, onmuda }: { nome: string; sim: boolean; meio?: boolean; onmuda: (trecho: boolean) => void } = $props();
  let trecho = false;
</script>

<label><input type="checkbox" aria-label={nome} checked={sim} indeterminate={meio && !sim} onclick={(e) => (trecho = e.shiftKey)} onchange={() => onmuda(trecho)} /></label>

<style>
  label {
    display: grid;
    place-items: center;
    width: var(--alvo);
    height: var(--alvo);
    margin: auto;
    cursor: pointer;
  }
  input {
    appearance: none;
    width: 17px;
    height: 17px;
    margin: 0;
    border: 1.5px solid var(--fio-2, #b9babd);
    border-radius: 5px;
    background: var(--papel) center / 13px no-repeat;
    cursor: pointer;
    transition: background-color 140ms, border-color 140ms;
  }
  label:hover input {
    border-color: var(--cor);
  }
  input:checked,
  input:indeterminate {
    border-color: var(--cor);
    background-color: var(--cor);
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='%23fff' stroke-width='3.4' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='M5 12.5l4.5 4.5L19 7.5'/%3E%3C/svg%3E");
  }
  input:indeterminate {
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='%23fff' stroke-width='3.4' stroke-linecap='round'%3E%3Cpath d='M6 12h12'/%3E%3C/svg%3E");
  }
</style>
