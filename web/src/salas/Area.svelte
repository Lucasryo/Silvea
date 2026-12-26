<script lang="ts">
  import { tick } from 'svelte';

  /** De que especialidade é o serviço. As da casa ficam à vista; a que falta se escreve ali mesmo. */
  interface Props { areas: string[]; valor: string; onmuda: (v: string) => void }
  const { areas, valor, onmuda }: Props = $props();
  const id = $props.id();
  let escreve = $state(false);
  let texto = $state('');
  let campo = $state<HTMLInputElement>();
  const todas = $derived(valor && !areas.includes(valor) ? [...areas, valor] : areas);
  async function outra(): Promise<void> {
    escreve = true;
    texto = '';
    await tick();
    campo?.focus();
  }
  function fim(vale: boolean): void {
    if (!escreve) return;
    escreve = false;
    const v = texto.trim();
    if (vale && v.length > 1 && v !== valor) onmuda(v);
  }
  function tecla(e: KeyboardEvent): void {
    if (e.key !== 'Enter' && e.key !== 'Escape') return;
    e.preventDefault();
    e.stopPropagation();
    fim(e.key === 'Enter');
  }
</script>

<div class="campo">
  <span class="rotulo" id="{id}a">Especialidade</span>
  <div class="linha quebra" role="group" aria-labelledby="{id}a">
    {#each todas as a (a)}<button type="button" class="pilula" aria-pressed={a === valor} onclick={() => onmuda(a === valor ? '' : a)}>{a}</button>{/each}
    {#if escreve}<input bind:this={campo} class="entrada" aria-label="Outra especialidade" maxlength="80" autocomplete="off" placeholder="Escreva e dê Enter" bind:value={texto} onkeydown={tecla} onblur={() => fim(true)} />
    {:else}<button type="button" class="pilula" onclick={outra}>Outra</button>{/if}
  </div>
</div>

<style>
  .linha {
    gap: 7px;
  }
  .entrada {
    width: 190px;
    min-height: var(--alvo);
  }
</style>
