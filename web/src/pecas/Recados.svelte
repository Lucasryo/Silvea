<script lang="ts">
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { coberta as cobriu } from '../nucleo/coberta.svelte';
  import { parado } from '../nucleo/parado.svelte';
  import Icone from './Icone.svelte';
  import { palco } from './palco';
  /** Fica sempre na página: o leitor de tela só anuncia região que já existia. */
  let casa: HTMLDivElement;
  let caixa: HTMLDivElement;
  let carta: HTMLElement | null = null;
  let pe: Element | null = null;
  /** Com janela aberta o leitor de tela não ouve nada fora dela: o próprio recado, lá dentro, é o aviso. */
  let naJanela = $state(false);
  /**
   * O botão da janela fica no pé dela: se o recado cairia em cima, ele vai para o alto. Vale o lugar de verdade do recado,
   * que na consulta é acima do pé da tela, e o lugar final da carta, sem contar a entrada animada.
   */
  function desvia(): void {
    caixa.classList.remove('alto');
    caixa.style.bottom = '';
    let r = caixa.getBoundingClientRect();
    // O pé da consulta quebra em duas linhas, solta enquanto se escreve e anda com a rolagem: vale onde ele está agora.
    const p = pe?.isConnected ? pe.getBoundingClientRect() : null;
    if (p?.height && p.top < r.bottom + 12 && p.bottom > r.top && p.top > innerHeight / 3) {
      caixa.style.bottom = `${innerHeight - p.top + 12}px`;
      r = caixa.getBoundingClientRect();
    }
    const j = carta;
    caixa.classList.toggle('alto', Boolean(j && j.offsetTop + j.offsetHeight > r.top && j.offsetTop < r.bottom && j.offsetLeft < r.right && j.offsetLeft + j.offsetWidth > r.left));
  }
  // A janela cresce quando a lista dela chega, e só depois ela mesma se ajeita na tela: vale medir no quadro seguinte também.
  const olhoDaCarta = new ResizeObserver(() => {
    desvia();
    requestAnimationFrame(desvia);
  });
  /** Sobe para a camada de cima, dentro da janela aberta: fora dela o recado aparece, mas não aceita toque. */
  function aloja(): void {
    const onde = palco(document.querySelectorAll('dialog'), document.activeElement) ?? casa;
    const p = document.querySelector('footer.pe') ?? document.querySelector('.pagina .assina, .pagina .recebe-aqui');
    if (caixa.parentElement === onde && caixa.matches(':popover-open') && p === pe) return;
    pe = p;
    const foco = caixa.contains(document.activeElement) ? (document.activeElement as HTMLElement) : null;
    if (caixa.matches(':popover-open')) caixa.hidePopover();
    onde.append(caixa);
    caixa.showPopover();
    olhoDaCarta.disconnect();
    naJanela = onde !== casa;
    carta = onde === casa ? null : onde.querySelector<HTMLElement>('.carta-pop');
    if (carta) olhoDaCarta.observe(carta);
    if (pe) olhoDaCarta.observe(pe);
    requestAnimationFrame(desvia);
    foco?.focus({ preventScroll: true });
  }
  /** Com a tela travada o recado espera: ele pode ter nome de paciente. */
  const coberta = $derived(parado.travada || cobriu.agora);
  const atual = $derived(coberta ? null : avisos.atual);
  $effect(() => {
    if (!coberta) return;
    void avisos.atual;
    avisos.segura();
    return () => avisos.segue();
  });
  $effect(() => {
    if (!atual) return;
    if (caixa.matches(':popover-open')) caixa.hidePopover();
    caixa.classList.remove('alto');
    aloja();
    // Janela que abre ou fecha com o recado na tela leva o recado junto.
    const olho = new MutationObserver(aloja);
    olho.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ['open'] });
    // O pé solta com o cursor no texto e prende quando ele sai, e isso não muda o tamanho dele.
    const anda = (): void => void requestAnimationFrame(desvia);
    for (const q of ['focusin', 'focusout', 'scroll']) addEventListener(q, anda, { capture: true, passive: true });
    return () => {
      for (const q of ['focusin', 'focusout', 'scroll']) removeEventListener(q, anda, { capture: true });
      olho.disconnect();
      olhoDaCarta.disconnect();
      if (caixa.matches(':popover-open')) caixa.hidePopover();
      casa?.append(caixa);
    };
  });
</script>

<!-- Fora do papel: um bloco vazio depois da folha pede outra página. -->
<div role="status" aria-live="polite" class="so-leitor sem-papel">{atual?.texto ?? ''}{!coberta && festa.atual ? `${festa.atual.titulo}. ${festa.atual.texto}` : ''}</div>
<div bind:this={casa} class="sem-papel"><div bind:this={caixa} popover="manual" class="recado">
  {#if atual}
    {#key atual.id}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class={['faixa', { saindo: avisos.saindo }]} role={naJanela ? 'alert' : undefined} onpointerenter={() => avisos.segura()} onpointerleave={() => avisos.segue()}>
        {#if atual.tom === 'ruim'}<span class="ruim"><Icone nome="alerta" /></span>{/if}
        <span>{atual.texto}</span>
        {#if atual.acao}<button onclick={() => avisos.age()}>{atual.acao.nome}</button>{/if}
        <button class="fecha" aria-label="Fechar recado" onclick={() => avisos.fecha()}><Icone nome="x" /></button>
      </div>
    {/key}
  {/if}
</div></div>

{#if festa.atual && !coberta}
  {#key festa.atual}
    <!-- Na camada de cima, senão a comemoração passa por trás do cartão aberto. -->
    <div class="festa" aria-hidden="true" popover="manual" {@attach (no) => (no as HTMLElement).showPopover()}>
      <div class="gotas">{#each Array.from({ length: 10 }, (_, i) => i) as i (i)}<i style:--a="{i * 36}deg" style:--d="{(i % 3) * 30}ms"></i>{/each}</div>
      <span class="selo"><svg width="44" height="44" viewBox="0 0 24 24" fill="none" stroke="var(--papel)" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path pathLength="1" d="M5 12.5l4.5 4.5L19 7.5" /></svg></span>
      <strong>{festa.atual.titulo}</strong>
      <span>{festa.atual.texto}</span>
    </div>
  {/key}
{/if}

<style>
  .recado {
    position: fixed;
    inset: auto 0 24px;
    margin: 0 auto;
    padding: 0;
    border: 0;
    background: none;
    width: max-content;
    max-width: calc(100vw - 24px);
    overflow: visible;
  }
  /* Com linhas marcadas, a barra delas ocupa o pé: o recado sobe, e os dois se leem. */
  :global(body:has(.lote[role='toolbar'])) .recado:not(:global(.alto)) {
    bottom: calc(88px + var(--menu));
  }
  /* No celular, a barra de baixo é o caminho de saída: o recado fica acima dela. */
  @media (max-width: 900px) {
    :global(body:has(nav.barra)) .recado:not(:global(.alto)) {
      bottom: calc(74px + env(safe-area-inset-bottom));
    }
  }
  @media (max-width: 760px) {
    :global(body:has(.lote[role='toolbar'])) .recado:not(:global(.alto)) {
      bottom: 204px;
    }
  }
  /* No Assistente, a caixa mora no pé: o recado fica acima dela. */
  :global(body:has(.assistente:not(.vazia))) .recado:not(:global(.alto)) {
    bottom: calc(124px + var(--menu));
  }
  @media (max-width: 900px) {
    :global(body:has(.assistente:not(.vazia))) .recado:not(:global(.alto)) {
      bottom: calc(186px + env(safe-area-inset-bottom));
    }
  }
  .recado:global(.alto) {
    inset: 12px 0 auto;
  }
  .faixa {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 44px;
    padding: 4px 4px 4px 18px;
    border-radius: var(--r-g);
    background: var(--faixa, var(--tinta));
    color: #fff;
    font-weight: 500;
    box-shadow: var(--sombra-alta);
    animation: chega 320ms var(--curva);
  }
  .faixa > span {
    margin-right: 6px;
  }
  .saindo {
    opacity: 0;
    transform: translateY(8px);
    transition: opacity 140ms, transform 140ms;
  }
  .ruim {
    color: var(--ambar);
  }
  .faixa button {
    min-height: var(--alvo);
    padding: 0 14px;
    border-radius: var(--r);
    font-weight: 600;
    color: var(--ambar);
  }
  .faixa button:hover {
    background: rgb(255 255 255 / 0.1);
  }
  .faixa button:focus-visible {
    outline-color: #fff;
  }
  .faixa .fecha {
    display: grid;
    place-items: center;
    flex: none;
    width: var(--alvo);
    padding: 0;
    color: #fff;
  }
  @keyframes chega {
    from {
      opacity: 0;
      transform: translateY(20px) scale(0.96);
    }
  }
  .festa {
    position: fixed;
    inset: 42% auto auto 50%;
    overflow: visible;
    border: 0;
    display: grid;
    justify-items: center;
    gap: 6px;
    width: 280px;
    margin: -100px 0 0 -140px;
    padding: 30px 24px 26px;
    border-radius: var(--r-g);
    background: var(--papel);
    box-shadow: var(--sombra-alta);
    text-align: center;
    color: var(--tinta-2);
    pointer-events: none;
    animation: festa 2800ms var(--curva) both;
  }
  .festa strong {
    margin-top: 10px;
    font-size: 16px;
    letter-spacing: -0.02em;
    color: var(--tinta);
  }
  .selo {
    display: grid;
    place-items: center;
    width: 76px;
    height: 76px;
    border-radius: 50%;
    background: var(--feito);
    animation: pula 560ms var(--curva) both;
  }
  .selo path {
    stroke-dasharray: 1;
    animation: traca 420ms 260ms var(--curva) backwards;
  }
  .gotas {
    position: absolute;
    left: 50%;
    top: 68px;
  }
  .gotas i {
    position: absolute;
    width: 10px;
    height: 10px;
    margin: -5px;
    border-radius: 50% 2px 50% 50%;
    background: var(--ambar);
    opacity: 0;
    animation: respinga 900ms calc(120ms + var(--d)) var(--curva);
  }
  .gotas i:nth-child(even) {
    background: var(--cor);
  }
  @keyframes festa {
    from {
      opacity: 0;
      transform: scale(0.8);
    }
    14%,
    88% {
      opacity: 1;
      transform: none;
    }
    to {
      opacity: 0;
      transform: scale(0.96);
    }
  }
  @keyframes pula {
    from {
      transform: scale(0.2);
    }
    60% {
      transform: scale(1.12);
    }
  }
  @keyframes traca {
    from {
      stroke-dashoffset: 1;
    }
  }
  @keyframes respinga {
    from {
      opacity: 1;
      transform: rotate(var(--a)) translateY(-20px) scale(0.4);
    }
    to {
      opacity: 0;
      transform: rotate(var(--a)) translateY(-104px) scale(1);
    }
  }
</style>
