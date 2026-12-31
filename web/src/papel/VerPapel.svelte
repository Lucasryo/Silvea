<script lang="ts">
  import { onDestroy, untrack, type Snippet } from 'svelte';
  import { ErroApi, recado } from '../nucleo/api';
  import { noAppDoIphone } from '../nucleo/aparelho';
  import { noAndroid } from '../nucleo/noapp';
  import { guardaNoAparelho, paraVer, pega } from '../nucleo/envio';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';

  /**
   * O papel pronto, igual ao que sai na impressora. Com mais de uma folha, cada uma tem a sua aba. `escolha` é o que
   * muda o papel sem fechar: trocou o caminho, o papel chega de novo. `mais` é o que dá para fazer com ele depois.
   */
  interface Props { titulo: string; sub?: string; folhas: { nome: string; caminho: string }[]; de: Origem | undefined; onfecha: () => void; escolha?: Snippet; mais?: Snippet }
  const { titulo, sub = '', folhas, de, onfecha, escolha, mais }: Props = $props();
  let vez = $state('0');
  let ver = $state.raw<{ url: string; blob: Blob; nome: string } | null>(null);
  let erro = $state('');
  let tenta = $state(true);
  let quadro = $state<HTMLIFrameElement>();
  // Celular não mostra PDF dentro da página: ali o papel abre no leitor do aparelho.
  const noApp = noAndroid || noAppDoIphone();
  const cabe = !noApp && navigator.pdfViewerEnabled !== false && !matchMedia('(max-width: 760px)').matches;
  const solta = (): void => {
    if (ver) URL.revokeObjectURL(ver.url);
    ver = null;
  };
  onDestroy(solta);
  /** De perto, a folha enche a largura. Bobina é estreita: assim ficaria enorme, então começa inteira. */
  let inteira = $state<boolean | null>(null);
  const caminho = $derived((folhas[Number(vez)] ?? folhas[0]!).caminho);
  const bobina = $derived(/[?&]papel=bobina/.test(caminho));
  const deitada = $derived(/[?&]dias=[2-9]/.test(caminho));
  const toda = $derived(inteira ?? bobina);
  async function abre(qual: string): Promise<void> {
    solta();
    erro = '';
    tenta = true;
    try {
      const { blob, nome } = await pega(qual);
      const v = await paraVer(blob);
      if (caminho !== qual) return void (v && URL.revokeObjectURL(v.url));
      if (v) ver = { url: v.url, blob, nome: nome || `${titulo}.pdf` };
      else erro = 'O papel não veio inteiro. Tente de novo.';
    } catch (e) {
      if (caminho !== qual) return;
      erro = recado(e);
      // Papel cancelado ou apagado não volta por insistência.
      tenta = !(e instanceof ErroApi) || e.status === 0 || e.status >= 500;
    }
  }
  // `abre` lê e troca `ver`: sem isto, cada papel que chega pede outro, sem fim.
  $effect(() => {
    const qual = caminho;
    untrack(() => void abre(qual));
  });
  function imprime(): void {
    try {
      quadro!.contentWindow!.focus();
      quadro!.contentWindow!.print();
    } catch {
      window.open(ver!.url, '_blank');
    }
  }
  /** Ctrl+P aqui é este papel, e não a tela que está atrás. */
  function tecla(e: KeyboardEvent): void {
    if (!(e.ctrlKey || e.metaKey) || e.key.toLowerCase() !== 'p') return;
    e.preventDefault();
    if (ver && cabe) imprime();
  }
</script>

<svelte:window onkeydown={tecla} />
<Pop {titulo} {sub} capa={cabe ? undefined : 'papel'} tipo="centro" largura={cabe && !bobina ? 860 : 440} {de} {onfecha}>
  <div class="pilha">
    {@render escolha?.()}
    {#if folhas.length > 1}<Segmento nome="Folha" valor={vez} opcoes={folhas.map((f, i) => ({ v: String(i), t: f.nome }))} onmuda={(v) => (vez = v)} />{/if}
    {#if erro}<p class="erro" role="alert">{erro}{#if tenta} <button class="bt link" onclick={() => abre(caminho)}>Tentar de novo</button>{/if}</p>
    {:else if !cabe}
      <div class={['folha curta', { veio: ver }]}><p>{ver ? 'O papel está pronto.' : 'Montando o papel'}</p></div>
    {:else if ver}{#key toda}<iframe class={['surge', { toda: toda && !deitada, bobina }]} bind:this={quadro} src="{ver.url}#toolbar=0&navpanes=0&view={toda ? 'Fit' : 'FitH'}" title={titulo}></iframe>{/key}
    {:else}<div class="folha" role="status"><p>Montando o papel</p></div>{/if}
    {@render mais?.()}
  </div>
  {#snippet pe(fecha)}
    {#if erro}<button class="bt" onclick={fecha}>Fechar</button>
    {:else}<div class="linha pe">
      {#if cabe}{#if !bobina}<button class="bt zoom" disabled={!ver} onclick={() => (inteira = !toda)}>{toda ? 'Ver de perto' : 'Folha inteira'}</button>{/if}<button class="bt tinta" disabled={!ver} onclick={imprime}>Imprimir</button>
      {:else if noApp}<button class="bt tinta cresce" disabled={!ver} onclick={() => ver && guardaNoAparelho(ver.blob, ver.nome)}>Abrir, imprimir ou guardar</button>
      {:else}<a class={['bt tinta cresce', { parado: !ver }]} aria-disabled={!ver} href={ver?.url} target="_blank" rel="noopener">Abrir o papel</a>{/if}
      {#if !noApp}<button class={['bt', { cresce: !cabe }]} disabled={!ver} onclick={() => ver && guardaNoAparelho(ver.blob, ver.nome)}>Guardar{cabe ? ' no aparelho' : ''}</button>{/if}
    </div>{/if}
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
  /* A moldura acompanha o papel: sem isto, o leitor enche os lados de cinza escuro. */
  .toda {
    width: min(100%, calc(min(66vh, 760px) * 0.72));
    margin: 0 auto;
  }
  .toda.bobina {
    width: min(100%, calc(min(66vh, 760px) * 0.56));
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
  .curta {
    height: 168px;
  }
  .pe {
    flex: 1;
    flex-wrap: wrap;
  }
  .pe .bt {
    white-space: nowrap;
  }
  .zoom {
    margin-right: auto;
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
</style>
