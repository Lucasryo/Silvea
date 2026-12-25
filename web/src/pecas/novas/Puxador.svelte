<script lang="ts">
  /** Puxar um número e ver a conta responder: o rótulo, o valor em palavras e a barra, com a parte puxada em âmbar. */
  let { v = $bindable(), min, max, passo = 1, rotulo, diz, fala, foco = false }: { v: number; min: number; max: number; passo?: number; rotulo: string; diz: string; fala?: string; foco?: boolean } = $props();
</script>

<label><span>{rotulo} <b>{diz}</b></span><input class="puxador" type="range" {min} {max} step={passo} bind:value={v} aria-valuetext={fala ?? diz} data-foco={foco || undefined} style:--p="{((v - min) * 100) / Math.max(1, max - min)}%" /></label>

<style>
  span {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    font-size: 13px;
  }
</style>
