<script lang="ts">
  import { recado } from '../nucleo/api';
  import { guardaNoAparelho } from '../nucleo/envio';
  import Icone from '../pecas/Icone.svelte';
  import { arquivo } from './porta';
  import type { Pdf } from './tipos';

  /** O arquivo assinado, para mandar à farmácia ou à empresa. O celular que sabe compartilhar abre a folha dele direto. */
  const { pdfs, principal = false }: { pdfs: Pdf[]; principal?: boolean } = $props();
  let indo = $state<number | null>(null);
  let erro = $state('');
  async function manda(p: Pdf): Promise<void> {
    if (indo !== null) return;
    indo = p.folha;
    erro = '';
    try {
      const { blob, nome } = await arquivo(`/papel?folha=${p.folha}`);
      const f = new File([blob], nome || 'documento.pdf', { type: 'application/pdf' });
      if (matchMedia('(pointer: coarse)').matches && navigator.canShare?.({ files: [f] })) {
        try {
          await navigator.share({ files: [f], title: p.titulo });
        } catch (e) {
          // Fechar a folha de compartilhar é desistir, não é erro. Recusa do aparelho cai no guardar.
          if (!(e instanceof DOMException && e.name === 'AbortError')) guardaNoAparelho(blob, f.name);
        }
      } else guardaNoAparelho(blob, f.name);
    } catch (e) {
      erro = recado(e);
    }
    indo = null;
  }
</script>

<div class="pdfs sem-papel">
  {#each pdfs as p (p.folha)}<button class={['bt todo', { tinta: principal && pdfs.length === 1 }]} disabled={indo !== null} onclick={() => manda(p)}><Icone nome="baixa" />{indo === p.folha ? 'Buscando' : pdfs.length === 1 ? 'Baixar o PDF assinado' : `Baixar ${p.titulo.charAt(0).toLowerCase()}${p.titulo.slice(1)}`}</button>{/each}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
</div>

<style>
  .pdfs {
    display: grid;
    gap: 10px;
  }
</style>
