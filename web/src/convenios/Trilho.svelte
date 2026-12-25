<script lang="ts">
  import { reais } from '../nucleo/dinheiro';
  import { plural } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { emperrou, grossura, NOME, PARADAS } from './regra';
  import type { Linha, Parada } from './tipos';

  /**
   * O dinheiro de um convênio como uma linha com paradas. O trilho engrossa onde há mais dinheiro parado, e o que foi
   * negado sai da linha e volta para ela quando a clínica recupera. A gota fica na parada aberta.
   */
  interface Props { l: Linha; maior: number; i: number; vez: Parada | null; onparada: (p: Parada) => void; onficha?: ((de: Origem) => void) | undefined }
  const { l, maior, i, vez, onparada, onficha }: Props = $props();
  const desvio = $derived(Boolean(l.negado && (l.negado.n || l.negado.perdido)));
</script>

<section class={['linha-dele sobe', { aberta: vez }]} style:--i={i} aria-label={l.nome}>
  <div class="quem">
    {#if onficha}<button class="nome" onclick={(e) => onficha(origemDe(e))}>{l.nome}<small>{l.sem_prazo ? 'Combinar os prazos' : 'O que foi combinado'}</small></button>{:else}<b class="nome">{l.nome}</b>{/if}
  </div>
  <div class="via" role="group" aria-label="As paradas de {l.nome}">
    {#each PARADAS as p, k (p)}
      {const x = $derived(l[p])}{const d = $derived(emperrou(l, p))}
      {#if p === 'negado' && !desvio}<span class="reto" style:--g="3px" style:grid-column={k + 1}></span>
      {:else}
        <button class={['parada', p, d.tom, { vez: vez === p, vazia: !x?.n }]} style:--g="{grossura(x?.valor ?? 0, maior)}px" style:grid-column={k + 1} data-linha={l.id} data-parada={p} aria-pressed={vez === p} aria-label="{NOME[p]}: {reais(x?.valor ?? 0)}, {plural(x?.n ?? 0, 'atendimento', 'atendimentos')}{d.t ? `. ${d.t}` : ''}" onclick={() => onparada(p)}>
          {#if p === 'negado'}<svg viewBox="0 0 100 40" preserveAspectRatio="none" aria-hidden="true"><path d="M0 8 C6 8 0 36 10 36 L80 36 C96 36 90 8 100 8" /></svg>{/if}
          <i class="ponto"></i>
          <span class="rot">{NOME[p]}{#if x?.n}<em>{x.n}</em>{/if}</span>
          <b class="val">{x?.valor || x?.n ? reais(x.valor) : 'Nada'}</b>
          {#if d.t}<span class="diz">{d.t}</span>{/if}
        </button>
      {/if}
    {/each}
    {#if vez}<i class={['gota', { baixo: vez === 'negado' }]} style:--k={PARADAS.indexOf(vez)}></i>{/if}
  </div>
</section>

<style>
  .linha-dele {
    display: grid;
    grid-template-columns: 184px minmax(0, 1fr);
    gap: 0 12px;
    padding: 20px 20px 16px;
    transition: background-color 220ms;
  }
  .linha-dele:global(+ .linha-dele) {
    border-top: 1px solid var(--linha);
  }
  .quem .nome {
    display: block;
    max-width: 100%;
    min-height: var(--alvo);
    text-align: left;
    font-weight: 600;
    border-radius: var(--r-p);
  }
  button.nome:hover small {
    color: var(--tinta);
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 400;
  }
  .via {
    position: relative;
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    align-items: start;
  }
  .parada {
    position: relative;
    grid-row: 1;
    display: grid;
    gap: 1px;
    min-width: 0;
    padding: 24px 14px 6px 0;
    text-align: left;
    border-radius: var(--r);
  }
  /* O trilho sai do ponto e vai até a parada seguinte. */
  .parada::before,
  .reto {
    content: '';
    position: absolute;
    left: 8px;
    right: -8px;
    top: 8px;
    height: var(--g);
    translate: 0 -50%;
    background: var(--linha-forte);
    transform-origin: left;
    animation: corre 520ms var(--curva) backwards;
    transition: height 320ms var(--curva), background-color 180ms;
  }
  .reto {
    position: relative;
    grid-row: 1;
    right: auto;
    width: 100%;
  }
  .parada.pago::before {
    display: none;
  }
  .parada.negado {
    padding-top: 54px;
  }
  /* O que foi negado sai da linha. Ela continua reta por cima. */
  .parada.negado::before {
    height: 3px;
  }
  svg {
    position: absolute;
    left: 8px;
    top: 0;
    width: 100%;
    height: 40px;
    overflow: visible;
    pointer-events: none;
  }
  path {
    fill: none;
    stroke: var(--linha-forte);
    stroke-width: min(var(--g), 8px);
    vector-effect: non-scaling-stroke;
    transition: stroke 180ms;
  }
  .ponto {
    position: absolute;
    left: 0;
    top: 0;
    width: 16px;
    height: 16px;
    border: 3px solid var(--tinta-2);
    border-radius: 50%;
    background: var(--papel);
    transition: border-color 180ms, scale 220ms var(--curva);
  }
  .negado .ponto {
    left: 24px;
    top: 28px;
  }
  .vazia .ponto {
    border-color: var(--linha-forte);
  }
  .atencao .ponto {
    border-color: var(--atencao);
  }
  .critico .ponto {
    border-color: var(--critico);
    background: var(--critico);
  }
  .parada:hover .ponto {
    scale: 1.2;
  }
  .parada:hover::before {
    background: var(--tinta-3);
  }
  .parada:hover path {
    stroke: var(--tinta-3);
  }
  .rot {
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 550;
  }
  .vez .rot {
    color: var(--tinta);
    font-weight: 650;
  }
  em {
    margin-left: 6px;
    color: var(--tinta-3);
    font-style: normal;
    font-weight: 450;
    font-variant-numeric: tabular-nums;
  }
  .val {
    font-size: 17px;
    font-weight: 650;
    letter-spacing: -0.01em;
    font-variant-numeric: tabular-nums;
  }
  .vazia .val {
    color: var(--tinta-3);
    font-weight: 450;
  }
  .diz {
    color: var(--tinta-2);
    font-size: 12.5px;
    line-height: 1.35;
  }
  .atencao .diz {
    color: var(--atencao);
    font-weight: 550;
  }
  .critico .diz {
    color: var(--critico);
    font-weight: 550;
  }
  /* Anda pela linha até a parada que se abre. */
  .gota {
    position: absolute;
    top: -4px;
    left: calc(var(--k) * 25% - 4px);
    width: 24px;
    height: 24px;
    border-radius: 50%;
    background: var(--cor);
    border: 6px solid var(--cor);
    outline: 4px solid var(--suave);
    pointer-events: none;
    transition: left 380ms var(--curva), top 380ms var(--curva);
    animation: nasce 280ms var(--curva);
  }
  .gota.baixo {
    top: 24px;
    left: calc(var(--k) * 25% + 20px);
  }
  @keyframes nasce {
    from {
      scale: 0;
    }
  }
  @keyframes corre {
    from {
      scale: 0 1;
    }
  }
  @media (max-width: 760px) {
    .linha-dele {
      grid-template-columns: minmax(0, 1fr);
      padding: 14px 14px 8px;
      gap: 4px;
    }
    .quem .nome {
      min-height: 44px;
    }
    /* Em pé, a linha desce, e o desvio entra um pouco para dentro. */
    .via {
      grid-template-columns: minmax(0, 1fr);
    }
    .reto {
      display: none;
    }
    .parada,
    .parada.negado {
      grid-column: 1 !important;
      grid-row: auto;
      grid-template-columns: minmax(0, 1fr) auto;
      align-items: baseline;
      min-height: 52px;
      padding: 4px 4px 8px 32px;
    }
    .parada.negado {
      padding-left: 52px;
    }
    .parada::before,
    .parada.negado::before {
      left: 10px;
      right: auto;
      top: 12px;
      bottom: -12px;
      width: min(var(--g), 10px);
      height: auto;
      translate: -50% 0;
      transform-origin: top;
      animation-name: desce;
    }
    .parada.negado::before {
      width: 3px;
    }
    svg {
      display: none;
    }
    .ponto {
      left: 2px;
      top: 6px;
    }
    .negado .ponto {
      left: 22px;
      top: 6px;
    }
    .negado .ponto::before {
      content: '';
      position: absolute;
      right: calc(100% + 3px);
      top: 3.5px;
      width: 9px;
      height: 3px;
      background: var(--linha-forte);
    }
    .diz {
      grid-column: 1 / -1;
    }
    .val {
      font-size: 15px;
    }
    .gota {
      display: none;
    }
    .vez .ponto {
      border-color: var(--cor);
      background: var(--cor);
      box-shadow: 0 0 0 4px var(--suave);
    }
    @keyframes desce {
      from {
        scale: 1 0;
      }
    }
  }
</style>
