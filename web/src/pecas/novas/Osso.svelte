<script lang="ts">
  /** O lugar da lista enquanto ela chega. Só aparece se demorar. */
  const { n = 6, alto = 48 }: { n?: number; alto?: number } = $props();
</script>

<div class="ossos" role="status"><span class="so-leitor">Buscando</span>{#each { length: n } as _, i (i)}<i style:--i={i} style:height="{alto}px"></i>{/each}</div>

<style>
  .ossos {
    display: grid;
    gap: 1px;
    border-radius: var(--r-g);
    overflow: hidden;
    animation: surge 300ms 350ms backwards;
  }
  i {
    background: var(--nevoa);
    animation: respira 1.3s calc(var(--i) * 90ms) ease-in-out infinite alternate;
  }
  @keyframes respira {
    to {
      opacity: 0.35;
    }
  }
</style>
