<script lang="ts" module>
  const MARCAS = import.meta.glob<string>('./marcas/*.png', { eager: true, import: 'default' });
</script>

<script lang="ts">
  /** A marca do banco, como ele a publica: sempre em chapa clara, que é o fundo dela. Sem marca, três pontos. Origem em `marcas/ORIGEM.md`. */
  const { id, t = 44 }: { id: string; t?: number } = $props();
  const src = $derived(MARCAS[`./marcas/${id}.png`]);
</script>

<span class="sempre-claro" style:--t="{t}px" aria-hidden="true">{#if src}<img {src} alt="" width={t} height={t} />{:else}<i></i><i></i><i></i>{/if}</span>

<style>
  span {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: center;
    gap: 4px;
    width: var(--t);
    height: var(--t);
    border: 1px solid var(--linha);
    border-radius: calc(var(--t) / 4);
    background: var(--papel);
    overflow: hidden;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: contain;
  }
  i {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--tinta-3);
  }
</style>
