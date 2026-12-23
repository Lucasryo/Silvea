<script lang="ts">
  import type { ModeloDocumento } from '../nucleo/tipos';
  /** De onde vem o texto do modelo, e se alguém ainda precisa ler. Vale para um ou para a lista toda. */
  const { de }: { de: Pick<ModeloDocumento, 'normas' | 'conferir'>[] } = $props();
  const normas = $derived([...new Map(de.flatMap((m) => m.normas).map((n) => [n.link, n])).values()]);
  const conferir = $derived(de.filter((m) => m.conferir).length);
</script>

{#if conferir || normas.length}
  <div class="fonte">
    {#if conferir}<p><b>{de.length === 1 ? 'Texto a conferir.' : 'Onde diz texto a conferir:'}</b> {de.length === 1 ? 'A' : 'a'} Silvea escreveu, e quem responde pela clínica ainda precisa ler antes de usar.</p>{/if}
    {#if normas.length}<p>Com base em {#each normas as n, i (n.link)}{i ? (i === normas.length - 1 ? ' e ' : ', ') : ''}<a href={n.link} target="_blank" rel="noreferrer">{n.nome}</a>{/each}.</p>{/if}
  </div>
{/if}

<style>
  .fonte {
    display: grid;
    gap: 6px;
    color: var(--tinta-2);
    font-size: 13px;
    line-height: 1.5;
    text-wrap: pretty;
  }
  b {
    font-weight: 600;
    color: var(--atencao);
  }
  a {
    color: var(--link);
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-decoration-thickness: 2px;
    text-underline-offset: 3px;
  }
</style>
