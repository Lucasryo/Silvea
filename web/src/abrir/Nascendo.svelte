<script lang="ts">
  import type { Jeito } from '../areas/sistemas';
  import { iniciais } from '../nucleo/texto';
  import Gota from '../pecas/Gota.svelte';
  import { imagemDe, type AreaAberta } from './dados';

  /** A clínica se formando: a gota se abre na peça da profissão, e a placa se escreve com o que a pessoa diz. */
  interface Props { area: AreaAberta | null; jeito: Jeito; nome: string; endereco: string; pessoa: string; registro: string; atende: boolean; pronta: boolean; teste: number | null; onde: string }
  const { area, jeito, nome, endereco, pessoa, registro, atende, pronta, teste, onde }: Props = $props();
  /** Guarda a peça só quando ela já chegou: a gota espera cheia, sem buraco no meio. */
  let chegou = $state('');
</script>

<aside class={{ pronta, quieta: onde === 'pediu' || onde === 'pedido' }} aria-label="A clínica até aqui">
  <div class={['peca', { aberta: area && chegou === area.id }]}>
    <span class="gota"><Gota t={132} /></span>
    {#if area}{#key area.id}<img src={imagemDe(area.id)} alt="" width="320" height="320" onload={() => (chegou = area.id)} />{/key}{/if}
  </div>
  {#if area}
    <div class="placa sobe">
      <p class={['nome', { falta: !nome }]}>{nome || 'A sua clínica'}</p>
      {#key endereco}<p class="end surge">{endereco || area.nome}</p>{/key}
      {#if pessoa}
        <div class="quem surge"><span class="rosto" aria-hidden="true">{iniciais(pessoa)}</span><span class="cresce"><b class="corta">{pessoa}</b><small>{atende ? registro || area.nome : 'Gerência'}</small></span></div>
      {/if}
      <p class="miudo rodape">{area.nome}, {jeito === 'sozinho' ? 'só você' : 'com equipe'}{#if teste}<span>{teste} dias de teste</span>{/if}</p>
    </div>
  {/if}
</aside>

<style>
  aside {
    display: grid;
    justify-items: center;
    min-width: 0;
  }
  .peca {
    position: relative;
    display: grid;
    place-items: center;
    width: 320px;
    height: 320px;
  }
  .peca > * {
    grid-area: 1 / 1;
  }
  .gota {
    transition: opacity 260ms, scale 520ms var(--curva);
  }
  .aberta .gota {
    opacity: 0;
    scale: 1.9;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: contain;
    clip-path: circle(0% at 50% 56%);
    opacity: 0;
  }
  .aberta img {
    opacity: 1;
    clip-path: circle(75% at 50% 56%);
    animation: abre 760ms var(--curva);
  }
  @keyframes abre {
    from {
      opacity: 0;
      clip-path: circle(12% at 50% 56%);
      transform: scale(0.82);
    }
    30% {
      opacity: 1;
    }
  }
  .placa {
    width: min(100%, 360px);
    margin-top: -26px;
    padding: 16px 18px 12px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: rgb(255 255 255 / 0.94);
    box-shadow: var(--sombra);
    position: relative;
    transition: transform 520ms var(--curva), box-shadow 520ms var(--curva), border-color 300ms;
  }
  .pronta .placa {
    border-color: var(--cor);
    box-shadow: var(--sombra-alta);
    transform: translateY(-8px) scale(1.02);
  }
  .nome {
    font-size: 19px;
    font-weight: 600;
    letter-spacing: -0.024em;
    line-height: 1.25;
    overflow-wrap: anywhere;
  }
  .falta {
    color: var(--tinta-3);
  }
  .end {
    color: var(--tinta-2);
    font-size: 13.5px;
    overflow-wrap: anywhere;
  }
  .quem {
    display: flex;
    align-items: center;
    gap: 11px;
    margin-top: 13px;
  }
  .rosto {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    background: var(--suave);
    font-size: 12.5px;
    font-weight: 600;
  }
  .quem b,
  .quem small {
    display: block;
  }
  .quem b {
    font-weight: 600;
  }
  .quem small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .rodape {
    display: flex;
    justify-content: space-between;
    gap: 10px;
    margin-top: 13px;
    padding-top: 10px;
    border-top: 1px solid var(--linha);
  }
  .quieta .placa {
    display: none;
  }
  @media (max-width: 860px) {
    /* No celular a peça e a placa ficam lado a lado, e a pergunta continua à vista. */
    aside {
      grid-template-columns: 92px minmax(0, 1fr);
      align-items: center;
      justify-items: start;
      gap: 12px;
      min-height: 96px;
    }
    .peca {
      width: 92px;
      height: 92px;
    }
    .gota :global(svg) {
      width: 54px;
      height: 54px;
    }
    .placa {
      width: 100%;
      margin: 0;
      padding: 0;
      border: 0;
      background: none;
      box-shadow: none;
    }
    .pronta .placa {
      transform: none;
      box-shadow: none;
    }
    .nome {
      font-size: 16px;
    }
    .quem {
      display: none;
    }
    .rodape {
      margin-top: 4px;
      padding: 0;
      border: 0;
      justify-content: flex-start;
      flex-wrap: wrap;
      gap: 0 10px;
    }
  }
</style>
