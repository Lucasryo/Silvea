<script lang="ts">
  import capa from '../vitrine/fotos/tarde-1000.avif';
  import { reais } from '../nucleo/dinheiro';
  import type { Banner, Desconto } from './cupons';

  /** O alto do site em miniatura, com o que está escrito. A pessoa vê o anúncio antes de ele ir para o ar. */
  const { b, cupom }: { b: Pick<Banner, 'lugar' | 'titulo' | 'texto' | 'botao'>; cupom?: Desconto | undefined } = $props();
  const titulo = $derived(b.titulo.trim() || 'O seu anúncio aqui');
  const menos = $derived(cupom ? (cupom.por_cento !== null ? `${cupom.por_cento}%` : reais(cupom.valor ?? 0)) : '');
</script>

<div class="site" aria-hidden="true">
  <img src={capa} alt="" />
  {#if b.lugar === 'faixa'}
    <div class="faixa"><p><b>{titulo}</b>{#if b.texto?.trim()}<span>{b.texto}</span>{/if}</p><em>{b.botao || 'Ver'}</em></div>
    <div class="barra"><b>silvea</b><i></i><i></i><i></i></div>
  {:else}
    <div class="veu"></div>
    <div class="janela">
      <h3>{titulo}</h3>
      {#if b.texto?.trim()}<p>{b.texto}</p>{/if}
      {#if menos}<div class="canhoto"><b>{menos}</b><small>{cupom!.meses === 1 ? 'a menos no primeiro mês' : `a menos por ${cupom!.meses} meses`}</small></div>{/if}
      <em>{b.botao || 'Ver'}</em>
    </div>
  {/if}
</div>

<style>
  .site {
    position: relative;
    display: grid;
    align-content: start;
    gap: 6px;
    width: 100%;
    height: 230px;
    padding: 10px;
    border-radius: var(--r-g);
    overflow: hidden;
    isolation: isolate;
  }
  img,
  .veu {
    position: absolute;
    inset: 0;
    z-index: -1;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .veu {
    background: rgb(23 24 26 / 0.42);
  }
  .faixa,
  .barra {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 12px;
    border-radius: 12px;
    background: #fff;
    color: #17181a;
    font-size: 12.5px;
  }
  .faixa {
    background: #17181a;
    color: #fff;
  }
  .faixa p {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
    line-height: 1.35;
  }
  .faixa span {
    margin-left: 6px;
    opacity: 0.8;
  }
  .barra i {
    width: 34px;
    height: 5px;
    border-radius: 3px;
    background: #e3e3e1;
  }
  .barra b {
    flex: 1;
  }
  em {
    padding: 5px 10px;
    border-radius: 7px;
    background: #f9b52b;
    color: #17181a;
    font-size: 12px;
    font-style: normal;
    font-weight: 600;
    white-space: nowrap;
  }
  .janela {
    display: grid;
    align-self: center;
    justify-self: center;
    justify-items: start;
    gap: 8px;
    width: min(250px, 100%);
    max-height: 208px;
    margin-top: 1px;
    padding: 16px;
    border-radius: 16px;
    background: #fff;
    color: #17181a;
    font-size: 12.5px;
    line-height: 1.35;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  h3 {
    font-size: 18px;
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.1;
  }
  .canhoto {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    border-radius: 9px;
    background: #f9b52b;
  }
  .canhoto b {
    font-size: 17px;
    font-weight: 600;
    white-space: nowrap;
  }
</style>
