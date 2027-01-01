<script lang="ts">
  import type { Jeito } from '../areas/sistemas';
  import { primeiroDia } from '../primeiro/montado';
  import type { Respostas } from '../primeiro/respostas';
  import { iniciais } from '../nucleo/texto';
  import Gota from '../pecas/Gota.svelte';
  import { focoDe, fotoDe, type AreaAberta } from './dados';

  /** A clínica se formando: a foto é a da profissão, e a placa se escreve com o que a pessoa diz. */
  interface Props { area: AreaAberta | null; jeito: Jeito; nome: string; endereco: string; pessoa: string; atende: boolean; pronta: boolean; teste: number | null; plano: string; onde: string; /** As respostas até aqui: montam o primeiro dia na placa. */ tres: Respostas | null; /** Antes da primeira resposta não se adivinha quem trabalha nem o plano. */ respondido?: boolean }
  const { area, jeito, nome, endereco, pessoa, atende, pronta, teste, plano, onde, tres, respondido = true }: Props = $props();
  const id = $derived(area?.id ?? null);
  const dia = $derived(tres ? primeiroDia(tres, id === 'veterinaria' ? 'animais' : 'pacientes') : []);
</script>

<aside class={{ pronta, quieta: onde === 'pediu' || onde === 'pedido' }} aria-label="A clínica até aqui">
  {#key id}<img class="paisagem" src={fotoDe(id)} srcset="{fotoDe(id)} {id ? 640 : 1000}w, {fotoDe(id, true)} {id ? 1280 : 2000}w" sizes={id ? '(max-width: 860px) 100vw, 50vw' : '100vw'} style:object-position={focoDe(id)} alt="" />{/key}
  {#if !area}<span class="gota"><Gota t={96} /></span>{/if}
  {#if area}
    <div class="placa sobe">
      <p class={['nome', { falta: !nome }]}>{nome || 'A sua clínica'}</p>
      {#key endereco}<p class="end surge">{endereco || area.nome}</p>{/key}
      {#if dia.length}
        <div class="dia surge"><small>O seu primeiro dia</small><ol>{#each dia as d (d)}<li class="surge">{d}</li>{/each}</ol></div>
      {/if}
      {#if pessoa}
        <div class="quem surge"><span class="rosto" aria-hidden="true">{iniciais(pessoa)}</span><span class="cresce"><b class="corta">{pessoa}</b><small>{atende ? area.nome : 'Gerência'}</small></span></div>
      {/if}
      <p class={['miudo rodape', { cedo: !respondido }]}>{area.nome}{respondido ? (jeito === 'sozinho' ? ', só você' : ', com equipe') : ''}{#if respondido && (teste || plano)}<span>{plano ? `Plano ${plano}` : ''}{plano && teste ? ', ' : ''}{teste ? `${teste} ${teste === 1 ? 'dia grátis' : 'dias grátis'}` : ''}</span>{/if}</p>
    </div>
  {/if}
</aside>

<style>
  aside {
    position: sticky;
    top: 12px;
    display: grid;
    align-content: end;
    justify-items: start;
    height: calc(100dvh - 80px);
    min-height: 520px;
    min-width: 0;
    padding: 20px;
    border-radius: 26px;
    overflow: hidden;
    background: var(--nevoa);
  }
  .paisagem {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    animation: abre 900ms var(--curva);
  }
  @keyframes abre {
    from {
      opacity: 0;
      scale: 1.1;
      clip-path: circle(8% at 20% 80%);
    }
    to {
      clip-path: circle(150% at 20% 80%);
    }
  }
  .gota {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
  }
  .placa {
    width: min(100%, 380px);
    padding: 18px 20px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: #fff;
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
  .dia {
    margin-top: 12px;
    padding-top: 12px;
    border-top: 1px solid var(--linha);
  }
  .dia small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .dia ol {
    display: grid;
    gap: 7px;
    margin-top: 8px;
    counter-reset: d;
  }
  .dia li {
    position: relative;
    padding-left: 20px;
    font-weight: 500;
  }
  .dia li::before {
    content: '';
    position: absolute;
    top: 6px;
    left: 2px;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--cor);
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
  /* A área já está logo acima. No celular essa linha some, e fica esta. */
  @media (min-width: 861px) {
    .cedo {
      display: none;
    }
  }
  .quieta .placa {
    display: none;
  }
  @media (max-width: 860px) {
    /* No celular a paisagem vira uma faixa, e a pergunta continua à vista. */
    aside {
      position: relative;
      top: 0;
      height: 132px;
      min-height: 0;
      padding: 10px;
      border-radius: 20px;
    }
    .gota :global(svg) {
      width: 54px;
      height: 54px;
    }
    .placa {
      width: auto;
      max-width: 100%;
      padding: 8px 14px;
    }
    .pronta .placa {
      transform: none;
    }
    .nome {
      font-size: 16px;
    }
    .quem,
    .dia,
    .end {
      display: none;
    }
    .rodape {
      flex-wrap: wrap;
      gap: 0 10px;
      margin-top: 2px;
      padding: 0;
      border: 0;
    }
  }
  /* Deitado, o `app.css` solta o que gruda. Esta faixa segura a própria foto: solta, a foto cobria a página. */
  @media (max-height: 560px) {
    :global(main.dupla) aside {
      position: relative !important;
      top: 0;
    }
  }
</style>
