<script lang="ts">
  import { iniciais } from '../nucleo/texto';
  const { nome, t = 36, vivo = false }: { nome: string; t?: number; vivo?: boolean } = $props();
</script>

<span class="rosto" style:width="{t}px" style:height="{t}px" style:font-size="{t * 0.36}px" aria-hidden="true">{iniciais(nome)}{#if vivo}<i></i>{/if}</span>

<style>
  .rosto {
    position: relative;
    display: grid;
    place-items: center;
    flex: none;
    border-radius: 50%;
    background: var(--bandeja);
    color: var(--tinta-2);
    font-weight: 600;
  }
  i {
    position: absolute;
    right: 0;
    bottom: 0;
    width: 10px;
    height: 10px;
    border: 2px solid var(--papel);
    border-radius: 50%;
    background: var(--cor);
  }
</style>
