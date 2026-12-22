<script lang="ts">
  import { onDestroy, untrack, type Snippet } from 'svelte';
  import { recado } from '../nucleo/api';
  import { guardaNoAparelho, paraVer, pega } from '../nucleo/envio';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';

  /** O papel pronto, igual ao que sai na impressora. Com mais de uma folha, cada uma tem a sua aba. */
  interface Props { titulo: string; sub?: string; folhas: { nome: string; caminho: string }[]; de: Origem; onfecha: () => void; /** O que mais dá para fazer com este papel. */ mais?: Snippet }
  const { titulo, sub = '', folhas, de, onfecha, mais }: Props = $props();
  let vez = $state('0');
  let ver = $state.raw<{ url: string; blob: Blob; nome: string } | null>(null);
  let erro = $state('');
  let quadro = $state<HTMLIFrameElement>();
  // Celular não mostra PDF dentro da página: ali o papel abre no leitor do aparelho.
  const cabe = navigator.pdfViewerEnabled !== false && !matchMedia('(max-width: 760px)').matches;
  const solta = (): void => {
    if (ver) URL.revokeObjectURL(ver.url);
    ver = null;
  };
  onDestroy(solta);
  async function abre(i: number): Promise<void> {
    solta();
    erro = '';
    try {
      const { blob, nome } = await pega(folhas[i]!.caminho);
      const v = await paraVer(blob);
      if (vez !== String(i)) return void (v && URL.revokeObjectURL(v.url));
      if (v) ver = { url: v.url, blob, nome: nome || `${titulo}.pdf` };
      else erro = 'O papel não veio inteiro. Tente de novo.';
    } catch (e) {
      erro = recado(e);
    }
  }
  // `abre` lê e troca `ver`: sem isto, cada papel que chega pede outro, sem fim.
  $effect(() => {
    const i = Number(vez);
    untrack(() => void abre(i));
  });
  function imprime(): void {
    try {
      quadro!.contentWindow!.focus();
      quadro!.contentWindow!.print();
    } catch {
      window.open(ver!.url, '_blank');
    }
  }
</script>

<Pop {titulo} {sub} tipo="centro" largura={cabe ? 860 : 420} {de} {onfecha}>
  <div class="pilha">
    {#if folhas.length > 1}<Segmento nome="Folha" valor={vez} opcoes={folhas.map((f, i) => ({ v: String(i), t: f.nome }))} onmuda={(v) => (vez = v)} />{/if}
    {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => abre(Number(vez))}>Tentar de novo</button></p>
    {:else if !cabe}
      <div class={['folha', { veio: ver }]}><Icone nome="papel" t={34} /><p>{ver ? 'O papel está pronto.' : 'Montando o papel'}</p></div>
    {:else if ver}<iframe class="sobe" bind:this={quadro} src="{ver.url}#navpanes=0&view=FitH" title={titulo}></iframe>
    {:else}<div class="folha" role="status"><p>Montando o papel</p></div>{/if}
    {@render mais?.()}
  </div>
  {#snippet pe()}
    <div class="linha">
      {#if cabe}<button class="bt tinta cresce" disabled={!ver} onclick={imprime}><Icone nome="papel" t={18} />Imprimir</button>
      {:else}<a class={['bt tinta cresce', { parado: !ver }]} href={ver?.url} target="_blank" rel="noopener">Abrir o papel</a>{/if}
      <button class="bt cresce" disabled={!ver} onclick={() => ver && guardaNoAparelho(ver.blob, ver.nome)}>Guardar no aparelho</button>
    </div>
  {/snippet}
</Pop>

<style>
  iframe {
    width: 100%;
    height: min(66vh, 760px);
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .folha {
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 10px;
    height: min(66vh, 760px);
    border-radius: var(--r);
    background: linear-gradient(100deg, var(--nevoa) 40%, var(--linha) 50%, var(--nevoa) 60%) 0 0 / 300% 100%;
    color: var(--tinta-2);
    animation: passa 1.4s linear infinite;
  }
  .veio {
    background: var(--suave);
    color: var(--link);
    animation: none;
  }
  .parado {
    pointer-events: none;
    opacity: 0.5;
  }
  @keyframes passa {
    from {
      background-position: 100% 0;
    }
    to {
      background-position: 0 0;
    }
  }
  @media (max-width: 760px) {
    .folha {
      height: 200px;
    }
  }
</style>
