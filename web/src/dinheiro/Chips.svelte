<script lang="ts" generics="T extends string">
  /** Uma escolha entre poucas, em etiquetas que quebram a linha. Setas andam, como em qualquer grupo de rádio. */
  interface Props { nome: string; opcoes: { v: T; t: string }[]; valor: T | null; onmuda: (v: T) => void; mostra?: boolean }
  const { nome, opcoes, valor, onmuda, mostra = true }: Props = $props();
  const id = $props.id();
  let caixa: HTMLDivElement;
  const vez = $derived(opcoes.some((o) => o.v === valor) ? valor : opcoes[0]?.v);
  function anda(e: KeyboardEvent): void {
    const d = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0;
    if (!d || !opcoes.length) return;
    e.preventDefault();
    const i = (opcoes.findIndex((o) => o.v === vez) + d + opcoes.length) % opcoes.length;
    onmuda(opcoes[i]!.v);
    caixa.querySelectorAll<HTMLElement>('button')[i]?.focus();
  }
</script>

<div class="campo">
  {#if mostra}<span id="{id}n">{nome}</span>{/if}
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div bind:this={caixa} class="chips" role="radiogroup" aria-label={mostra ? undefined : nome} aria-labelledby={mostra ? `${id}n` : undefined} onkeydown={anda}>
    {#each opcoes as o (o.v)}<button type="button" role="radio" aria-checked={o.v === valor} tabindex={o.v === vez ? 0 : -1} onclick={() => onmuda(o.v)}>{o.t}</button>{/each}
  </div>
</div>

<style>
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  button {
    min-width: var(--alvo);
    min-height: var(--alvo);
    padding: 0 12px;
    text-align: center;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    font-size: 13px;
    font-weight: 550;
    transition: background-color 180ms, border-color 180ms;
  }
  button:hover {
    background: var(--nevoa);
  }
  [aria-checked='true'],
  [aria-checked='true']:hover {
    background: var(--suave);
    border-color: var(--cor);
    color: var(--link);
  }
</style>
