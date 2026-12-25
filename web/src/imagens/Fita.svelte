<script lang="ts">
  import { untrack } from 'svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, horaDe, MESES, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Mini from './Mini.svelte';
  import { diz, naLinha, nomeDo } from './regra';
  import type { Curto, NoTempo, Pedido } from './tipos';

  /**
   * A linha do tempo das imagens. Cada exame pende do dia em que foi feito, a distância entre dois segue o tempo que
   * passou, e a medida que se repete corre embaixo, no mesmo lugar de cada exame.
   */
  interface Props {
    estudos: Curto[];
    pedidos?: Pedido[];
    medidas?: NoTempo[];
    qual?: string;
    outra?: string;
    novos?: string[];
    escuro?: boolean;
    onabre: (e: Curto, de: Origem) => void;
    onpedido?: (p: Pedido, de: Origem) => void;
    onmedida?: (estudo: string, instancia: string, quadro: number, de: Origem) => void;
  }
  const { estudos, pedidos = [], medidas = [], qual = '', outra = '', novos = [], escuro = false, onabre, onpedido, onmedida }: Props = $props();
  const LARGO = $derived(escuro ? 74 : 148);
  let caixa = $state<HTMLDivElement>();
  let largura = $state(0);
  $effect(() => {
    const o = new ResizeObserver(([e]) => (largura = e!.contentRect.width));
    o.observe(caixa!);
    return () => o.disconnect();
  });
  /** Do mais antigo para o mais novo, e no fim o que ainda se espera. */
  const fila = $derived([...estudos].reverse());
  const n = $derived(fila.length + pedidos.length);
  const passo = $derived(LARGO + (escuro ? 10 : 18));
  const dentro = $derived(Math.max(largura, n * passo));
  const util = $derived(Math.max(1, dentro - LARGO));
  const lugar = $derived.by(() => {
    const p = naLinha([...fila.map((e) => e.feito_em), ...pedidos.map((x) => new Date(Math.max(sessao.agora, Date.parse(x.comeca_em))).toISOString())], passo / util);
    return p.map((x) => (n === 1 ? (escuro ? 0.5 : 0) : x) * util);
  });
  // O novo é o que interessa: a fita abre nele.
  let foi = '';
  $effect(() => {
    const c = caixa, d = dentro, alvo = fila.findIndex((e) => e.id === qual), l = lugar;
    if (!c || !largura || foi === `${qual}/${n}/${d}`) return;
    untrack(() => (foi = `${qual}/${n}/${d}`));
    c.scrollLeft = alvo >= 0 ? l[alvo]! - (largura - LARGO) / 2 : d;
  });
  const dia = (q: string): string => partes(q, sessao.fuso).dia;
  const curto = (d: string): string => `${+d.slice(8)} ${MESES[+d.slice(5, 7) - 1]!.slice(0, 3)}${d.slice(0, 4) === sessao.hoje.slice(0, 4) ? '' : ` ${d.slice(0, 4)}`}`;
  const quando = (e: Curto): string => (dia(e.feito_em) === sessao.hoje ? `Hoje, ${horaDe(e.feito_em, sessao.fuso)}` : curto(dia(e.feito_em)));
  const conta = (e: Curto): string => (e.quadros > e.imagens ? plural(e.quadros, 'quadro', 'quadros') : plural(e.imagens, 'imagem', 'imagens'));
  const linhas = $derived(
    medidas.map((m) => {
      const v = m.pontos.map((p) => p.valor), [a, z] = [Math.min(...v), Math.max(...v)];
      const pts = m.pontos.flatMap((p) => {
        const i = fila.findIndex((e) => e.id === p.estudo_id);
        return i < 0 ? [] : [{ ...p, x: lugar[i]! + LARGO / 2, y: 44 - (z > a ? (p.valor - a) / (z - a) : 0.5) * 22 }];
      });
      return { ...m, pts };
    }).filter((m) => m.pts.length),
  );
</script>

<div class={['fita', { escuro }]} bind:this={caixa} style:--l="{LARGO}px">
  <div class="dentro" style:width="{dentro}px">
    <ol aria-label="Exames, do mais antigo ao mais novo">
      {#each fila as e, i (e.id)}
        <li class="sobe" style:left="{lugar[i]}px" style:--i={Math.min(fila.length - i, 8)}>
          <button class={{ qual: e.id === qual, outra: e.id === outra, novo: novos.includes(e.id) }} aria-current={e.id === qual ? 'true' : undefined} onclick={(x) => onabre(e, origemDe(x.currentTarget.querySelector('.vidro')))}>
            <span class="vidro"><Mini i={e.capa} modalidade={e.modalidade} />{#if e.quadros > e.imagens && !escuro}<span class="filme" aria-hidden="true"></span>{/if}</span>
            <span class="ponto" aria-hidden="true"></span>
            <b class="corta">{escuro ? quando(e) : nomeDo(e)}</b>
            {#if !escuro}<small class="corta">{quando(e)}</small><small class="corta">{conta(e)}{e.marcas ? `, ${plural(e.marcas, 'medida', 'medidas')}` : ''}</small>{:else}<span class="so-leitor">{nomeDo(e)}</span>{/if}
          </button>
        </li>
      {/each}
      {#each pedidos as p, i (p.id)}
        <li class="sobe" style:left="{lugar[fila.length + i]}px" style:--i={0}>
          <button onclick={(x) => onpedido?.(p, origemDe(x))}>
            <span class="vidro espera"><span>Esperando o aparelho</span></span>
            <span class="ponto vivo" aria-hidden="true"></span>
            <b class="corta">{p.descricao}</b>
            <small class="corta">{dia(p.comeca_em) > sessao.hoje ? `Marcado, ${curto(dia(p.comeca_em))}` : `Pedido às ${horaDe(p.pedido_em, sessao.fuso)}`}</small>
          </button>
        </li>
      {/each}
    </ol>
    {#if linhas.length}
      <div class="medidas">
        {#each linhas as m (m.nome + m.unidade)}
          <section aria-label="{m.nome} no tempo">
            <h3>{m.nome}</h3>
            <svg aria-hidden="true" width={dentro} height="58"><polyline points={m.pts.map((p) => `${p.x},${p.y}`).join(' ')} /></svg>
            {#each m.pts as p, i (p.marca_id)}
              <button class={['valor', { agora: i === m.pts.length - 1 }]} style:left="{p.x}px" style:top="{p.y}px" aria-label="{m.nome}, {diz(p.valor, m.unidade)} em {diaCheio(dia(p.feito_em))}" onclick={(x) => onmedida?.(p.estudo_id, p.instancia_id, p.quadro, origemDe(x))}><i></i><span>{diz(p.valor, m.unidade)}</span></button>
            {/each}
          </section>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .fita {
    overflow-x: auto;
    overscroll-behavior-x: contain;
    scrollbar-width: thin;
  }
  .dentro {
    position: relative;
  }
  ol {
    position: relative;
    height: 212px;
  }
  .escuro ol {
    height: 88px;
  }
  /* A linha passa atrás dos pontos: o tempo é um só. */
  ol::before {
    content: '';
    position: absolute;
    top: 126px;
    right: 0;
    left: 0;
    height: 2px;
    border-radius: 2px;
    background: var(--linha-forte);
  }
  .escuro ol::before {
    top: 61px;
    background: #3a3b3e;
  }
  li {
    position: absolute;
    top: 0;
    width: var(--l);
  }
  li button {
    position: relative;
    display: block;
    width: 100%;
    border-radius: var(--r);
  }
  .vidro {
    display: block;
    height: 112px;
    border-radius: var(--r);
    overflow: hidden;
    background: #0c0c0d;
    transition: transform 220ms var(--curva), box-shadow 220ms var(--curva);
  }
  .escuro .vidro {
    height: 50px;
    border-radius: var(--r-p);
    opacity: 0.72;
  }
  li button:hover .vidro {
    transform: translateY(-3px);
    box-shadow: var(--sombra);
  }
  .escuro button:hover .vidro,
  .qual .vidro,
  .outra .vidro {
    opacity: 1;
  }
  .qual .vidro {
    box-shadow: 0 0 0 2px var(--cor);
  }
  .outra .vidro {
    box-shadow: 0 0 0 2px #cfcfcb;
  }
  .filme {
    position: absolute;
    top: 0;
    right: 0;
    left: 0;
    height: 112px;
    border-radius: var(--r);
    pointer-events: none;
    /* Os furos da película: este exame se mexe. */
    background: radial-gradient(circle, rgb(255 255 255 / 0.5) 0 1.6px, transparent 2px) 0 3px / 10px 6px repeat-x, radial-gradient(circle, rgb(255 255 255 / 0.5) 0 1.6px, transparent 2px) 0 calc(100% - 3px) / 10px 6px repeat-x;
  }
  .espera {
    display: grid;
    place-items: center;
    border: 1.5px dashed var(--linha-forte);
    background: var(--nevoa);
    color: var(--tinta-2);
    font-size: 13px;
    text-align: center;
  }
  .ponto {
    position: absolute;
    top: 122px;
    left: 50%;
    width: 10px;
    height: 10px;
    margin-left: -5px;
    border: 2px solid #fff;
    border-radius: 50%;
    background: var(--tinta-2);
    box-sizing: content-box;
    translate: 0 -2px;
  }
  .escuro .ponto {
    top: 58px;
    width: 6px;
    height: 6px;
    margin-left: -4px;
    border: 0;
    background: #8c8e92;
    translate: 1px 1px;
  }
  .qual .ponto,
  .novo .ponto,
  .vivo {
    background: var(--cor);
    border-radius: 50% 2px 50% 50%;
    rotate: -45deg;
  }
  .vivo {
    animation: respira 1.8s ease-in-out infinite;
  }
  .novo .vidro {
    animation: nasce 620ms var(--curva);
  }
  li b,
  li small {
    display: block;
  }
  li b {
    margin-top: 28px;
    font-weight: 600;
    line-height: 1.35;
  }
  .escuro li b {
    margin-top: 19px;
    color: #cfcfcb;
    font-size: 12px;
    font-weight: 500;
    text-align: center;
  }
  .escuro .qual b {
    color: #fff;
    font-weight: 600;
  }
  li small {
    color: var(--tinta-2);
    font-size: 12.5px;
    line-height: 1.4;
  }
  .medidas {
    margin-top: 6px;
  }
  .medidas section {
    position: relative;
    height: 74px;
    border-top: 1px solid var(--linha);
  }
  h3 {
    position: sticky;
    left: 0;
    display: inline-block;
    padding-top: 6px;
    font-size: 13px;
  }
  .medidas svg {
    position: absolute;
    top: 8px;
    left: 0;
  }
  polyline {
    fill: none;
    stroke: var(--linha-forte);
    stroke-width: 2;
    stroke-linejoin: round;
  }
  .valor {
    position: absolute;
    z-index: 1;
    display: grid;
    justify-items: center;
    min-width: 44px;
    margin-top: 8px;
    translate: -50% -5px;
    font-size: 13px;
    font-weight: 600;
  }
  .valor i {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--tinta-2);
    transition: scale 180ms var(--curva);
  }
  .valor:hover i {
    scale: 1.4;
  }
  .agora i {
    border-radius: 50% 2px 50% 50%;
    background: var(--cor);
    rotate: -45deg;
  }
  .valor span {
    padding-inline: 4px;
    background: #fff;
    white-space: nowrap;
  }
  @keyframes respira {
    50% {
      scale: 1.5;
    }
  }
  @keyframes nasce {
    from {
      transform: scale(0.1) translateY(60px);
      border-radius: 50% 8px 50% 50%;
      background: var(--cor);
    }
  }
</style>
