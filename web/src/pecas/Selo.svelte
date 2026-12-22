<script lang="ts">
  import type { Clinica } from '../nucleo/tipos';
  /** A marca da clínica. Sem logo, a inicial na cor dela. */
  const { clinica, t = 38 }: { clinica: Clinica; t?: number } = $props();
  let falhou = $state(false);
</script>

{#if clinica.logo && !falhou}
  <img src={clinica.logo} alt="" width={t} height={t} onerror={() => (falhou = true)} />
{:else}
  <span style:width="{t}px" style:height="{t}px" style:font-size="{t * 0.48}px" aria-hidden="true">{clinica.nome[0]}</span>
{/if}

<style>
  img {
    display: block;
    object-fit: contain;
    flex: none;
  }
  span {
    display: grid;
    place-items: center;
    flex: none;
    border-radius: 50%;
    background: var(--cor);
    color: #fff;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
</style>
