<script lang="ts">
  import { CENAS, CORES, FOTOS, type Capa } from './capas';

  /** A foto e a miniatura. É só imagem: o leitor de tela pula, e o título diz o que é. */
  const { nome }: { nome: Capa } = $props();
  const foto = $derived(CENAS[nome]);
  let x = $state(0);
  let y = $state(0);
  function anda(e: PointerEvent & { currentTarget: HTMLElement }): void {
    if (e.pointerType !== 'mouse') return;
    const r = e.currentTarget.getBoundingClientRect();
    x = (e.clientX - r.x) / r.width - 0.5;
    y = (e.clientY - r.y) / r.height - 0.5;
  }
</script>

{#snippet linhas(px: number, py: number, a: number, b: number)}<rect class="t2" x={px} y={py} width={a} height="5" rx="2.5" /><rect class="t3" x={px} y={py + 10} width={b} height="4" rx="2" />{/snippet}
{#snippet gota(cx: number, cy: number, k: number)}<g transform="translate({cx} {cy}) scale({k}) rotate(42) translate(-24 -26)"><path class="cor" d="M24 2C24 2 41 17.5 41 29.5A17 17 0 0 1 7 29.5C7 17.5 24 2 24 2Z" /><path class="veio" d="M24 0C24 11 14.5 14 16 22.5S31 29 31.5 37C31.8 41.5 28 45 25 48" /></g>{/snippet}
{#snippet certo(cx: number, cy: number)}<g class="certo" style:transform-origin="{cx}px {cy}px"><circle {cx} {cy} r="11" class="cor" /><path class="risco" d="M{cx - 4.5} {cy + 0.5}l3 3.2 6-6.6" /></g>{/snippet}

<div class="capa" aria-hidden="true" style:--x={x} style:--y={y} style:background-color={CORES[foto]} onpointermove={anda} onpointerleave={() => (x = y = 0)}>
  <img src={FOTOS[foto]} alt="" decoding="async" />
  <svg viewBox="0 0 320 156" preserveAspectRatio="xMidYMin slice" class="cena">
    {#if nome === 'agenda' || nome === 'fecha'}
      <rect class="folha" x="40" y="18" width="240" height="140" rx="12" />
      {#each ['Seg', 'Ter', 'Qua', 'Qui'] as d, i (d)}<text x={72 + i * 58} y="36">{d}</text>{#if i < 3}<path class="fio" d="M{98 + i * 58 + 1} 44v120" />{/if}{/each}
      {#each [[46, 50, 1], [46, 104, 2], [104, 78, 3], [162, 50, 4], [220, 50, 1], [220, 104, 5]] as [a, b, c] (`${a}${b}`)}<rect class="bloco" x={a} y={b} width="47" height="22" rx="5" /><rect x={a} y={b} width="3" height="22" rx="1.5" fill="var(--pasta-{c})" />{@render linhas(a! + 9, b! + 6, 26, 18)}{/each}
      {#if nome === 'agenda'}<g class="pousa"><rect class="cor" x="162" y="78" width="47" height="22" rx="5" /><rect class="sobre" x="171" y="84" width="28" height="5" rx="2.5" /><rect class="sobre fraco" x="171" y="92" width="18" height="4" rx="2" /></g>
      {:else}<g class="desce"><rect class="trava" x="157" y="44" width="57" height="100" /><path class="listra" d="M157 70l57-26M157 92l57-26M157 114l57-26M157 136l57-26" /></g>{/if}
    {:else if nome === 'ficha'}
      <rect class="folha" x="62" y="20" width="196" height="130" rx="12" />
      <circle class="bloco" cx="94" cy="50" r="17" /><g class="chega"><circle class="cor" cx="94" cy="46" r="6" /><path class="cor" d="M83 61a11 9 0 0 1 22 0z" /></g>
      <g class="escreve"><rect class="t1" x="122" y="40" width="104" height="7" rx="3.5" /></g><g class="escreve d2"><rect class="t3" x="122" y="54" width="66" height="5" rx="2.5" /></g>
      {#each [82, 104, 126] as a, i (a)}<rect class="bloco" x="78" y={a} width="164" height="15" rx="5" /><g class="escreve" style:animation-delay="{900 + i * 320}ms"><rect class="t2" x="86" y={a + 5} width={[92, 70, 112][i]} height="5" rx="2.5" /></g>{/each}
    {:else if nome === 'gente'}
      {#each [[109, 4], [211, 3]] as [a, c], i (a)}<g class={i ? 'junta outro' : 'junta'}><rect class="folha" x={a! - 46} y="26" width="92" height="104" rx="12" /><circle cx={a} cy="58" r="16" fill="var(--pasta-{c})" opacity="0.2" /><circle cx={a} cy="54" r="5.5" fill="var(--pasta-{c})" /><path d="M{a! - 10} 68a10 8 0 0 1 20 0z" fill="var(--pasta-{c})" />{@render linhas(a! - 28, 88, 56, 36)}</g>{/each}
      {@render certo(160, 78)}
    {:else if nome === 'celular'}
      <rect class="folha" x="118" y="14" width="84" height="150" rx="15" /><rect class="t3" x="146" y="21" width="28" height="4" rx="2" />
      <g class="fala"><rect class="bloco" x="127" y="38" width="54" height="25" rx="8" />{@render linhas(134, 44, 38, 24)}</g>
      <g class="fala d2"><rect class="cor" x="139" y="70" width="54" height="20" rx="8" /><rect class="sobre" x="147" y="77" width="34" height="5" rx="2.5" /></g>
      <g class="fala d3"><rect class="bloco" x="127" y="97" width="54" height="25" rx="8" />{@render linhas(134, 103, 30, 38)}</g>
    {:else if nome === 'assina' || nome === 'papel'}
      <g class="leque"><rect class="folha atras" x="98" y="20" width="124" height="150" rx="8" /></g><g class="leque outro"><rect class="folha atras" x="98" y="20" width="124" height="150" rx="8" /></g>
      <rect class="folha" x="98" y="16" width="124" height="150" rx="8" />
      <rect class="t1" x="112" y="30" width="54" height="6" rx="3" />
      {#each [46, 57, 68] as a, i (a)}<g class={{ escreve: nome === 'papel' }} style:animation-delay="{300 + i * 260}ms"><rect class="t3" x="112" y={a} width={[96, 88, 60][i]} height="4.5" rx="2" /></g>{/each}
      {#if nome === 'assina'}<path class="fio" d="M112 116h96" /><path class="tinta-viva" pathLength="1" d="M118 109c6-20 14-24 13-9s-7 13-3 4 11-17 12-7-2 11 3 3 8-11 9-3 3 7 8 1 6-7 10-3 8 5 24-2" />
      {:else}{#each [86, 97, 108] as a, i (a)}<g class="escreve" style:animation-delay="{1080 + i * 260}ms"><rect class="t3" x="112" y={a} width={[92, 96, 44][i]} height="4.5" rx="2" /></g>{/each}{@render certo(210, 116)}{/if}
    {:else if nome === 'recebe'}
      <rect class="folha" x="70" y="24" width="180" height="90" rx="14" /><rect class="t3" x="88" y="42" width="58" height="5" rx="2.5" />
      <text class="grande" x="87" y="78">R$</text><g class="escreve d2"><rect class="t1" x="118" y="63" width="76" height="15" rx="5" /></g>
      <rect class="bloco" x="88" y="94" width="144" height="6" rx="3" /><rect class="cor enche" x="88" y="94" width="144" height="6" rx="3" />{@render certo(228, 46)}
    {:else if nome === 'soma'}
      <rect class="folha" x="62" y="16" width="196" height="140" rx="12" />
      {#each [32, 54, 76] as a, i (a)}<g class="cai" style:animation-delay="{i * 220}ms"><circle cx="84" cy={a + 5} r="5" fill="var(--pasta-{i + 1})" opacity="0.75" /><rect class="t2" x="98" y={a + 2} width={[70, 54, 84][i]} height="5" rx="2.5" /><rect class="t1" x={[206, 212, 200][i]} y={a + 2} width={[36, 30, 42][i]} height="6" rx="3" /></g>{/each}
      <path class="fio" d="M78 98h164" /><rect class="t1" x="78" y="110" width="40" height="8" rx="4" /><g class="escreve d3"><rect class="cor" x="176" y="108" width="66" height="12" rx="6" /></g>
    {:else if nome === 'preco'}
      <rect class="folha" x="62" y="20" width="196" height="140" rx="12" />
      {#each [38, 66, 94] as a, i (a)}<rect class="t2" x="80" y={a} width={[64, 82, 52][i]} height="6" rx="3" /><g class="escreve" style:animation-delay="{400 + i * 260}ms"><rect class="cor" x={[186, 174, 198][i]} y={a - 3} width={[54, 66, 42][i]} height="12" rx="6" /></g>{#if i < 2}<path class="fio" d="M80 {a + 17}h160" />{/if}{/each}
    {:else if nome === 'sessoes'}
      <rect class="folha" x="40" y="36" width="240" height="72" rx="14" /><rect class="t2" x="58" y="51" width="70" height="6" rx="3" />
      {#each Array.from({ length: 8 }, (_, i) => i) as i (i)}<rect class="bloco" x={58 + i * 25.6} y="70" width="21" height="22" rx="6" />{#if i < 5}<rect class="cor brota" x={58 + i * 25.6} y="70" width="21" height="22" rx="6" style:animation-delay="{300 + i * 220}ms" style:transform-origin="{68.5 + i * 25.6}px 81px" />{/if}{/each}
    {:else if nome === 'regra'}
      <path class="caminho" d="M96 70h128" /><path class="caminho vai" pathLength="1" d="M96 70h128" />
      {#each [70, 160, 250] as a, i (a)}<g class="cai" style:animation-delay="{i * 260}ms"><rect class="folha" x={a - 34} y="42" width="68" height="56" rx="12" /><circle cx={a - 18} cy="58" r="5.5" class={i === 2 ? 'cor' : 't3'} />{@render linhas(a - 24, 74, 46, 30)}</g>{/each}
    {:else if nome === 'grafico'}
      <rect class="folha" x="56" y="16" width="208" height="150" rx="12" /><rect class="t1" x="74" y="32" width="60" height="7" rx="3.5" />
      {#each [30, 44, 36, 56, 50, 70] as a, i (i)}<rect class={i === 5 ? 'cor sobe-b' : 'barra sobe-b'} x={76 + i * 29} y={124 - a} width="19" height={a} rx="4" style:animation-delay="{i * 110}ms" style:transform-origin="0 124px" />{/each}
      <path class="fio" d="M74 125h172" />
    {:else if nome === 'aparelho'}
      <rect class="folha" x="72" y="22" width="150" height="94" rx="10" /><path class="base" d="M56 118h182l-7 9H63z" />
      <g class="gota-c">{@render gota(147, 68, 1)}</g>
      <g class="chega"><rect class="folha beira" x="206" y="50" width="48" height="88" rx="10" />{@render gota(230, 94, 0.58)}</g>
    {:else if nome === 'tarefa'}
      <rect class="folha" x="62" y="16" width="196" height="150" rx="12" />
      {#each [30, 58, 86, 114] as a, i (a)}<rect class="bloco" x="78" y={a} width="18" height="18" rx="5" />{@render linhas(108, a + 2, [104, 84, 112, 70][i]!, [60, 72, 48, 54][i]!)}{#if i < 2}<g class="certo" style:animation-delay="{600 + i * 500}ms" style:transform-origin="87px {a + 9}px"><rect class="cor" x="78" y={a} width="18" height="18" rx="5" /><path class="risco" d="M82.5 {a + 9.5}l3 3.2 6-6.6" /></g>{/if}{/each}
    {:else if nome === 'estoque'}
      <rect class="folha" x="46" y="16" width="228" height="150" rx="12" />
      {#each [[62, 36, 1], [130, 24, 3], [198, 40, 5]] as [a, h, c], i (a)}<g class="cai" style:animation-delay="{i * 220}ms"><rect x={a} y={72 - h!} width="58" height={h} rx="6" fill="var(--pasta-{c})" opacity="0.22" /><rect class="t2" x={a! + 10} y={72 - h! / 2 - 2.5} width="30" height="5" rx="2.5" /></g>{/each}
      <rect class="t3" x="58" y="74" width="204" height="4" rx="2" />
      {#each [[62, 26], [130, 40]] as [a, h], i (a)}<g class="cai" style:animation-delay="{660 + i * 220}ms"><rect class="bloco" x={a} y={130 - h!} width="58" height={h} rx="6" /><rect class="t3" x={a! + 10} y={130 - h! / 2 - 2.5} width="26" height="5" rx="2.5" /></g>{/each}
      <g class="pousa"><rect class="cor" x="198" y="96" width="58" height="34" rx="6" /><rect class="sobre" x="208" y="110" width="30" height="5" rx="2.5" /></g>
      <rect class="t3" x="58" y="132" width="204" height="4" rx="2" />
    {:else if nome === 'traz'}
      {#each [0, 1, 2] as i (i)}<g class="voa" style:animation-delay="{i * 320}ms"><rect class="folha" x={34 + i * 14} y={34 + i * 24} width="50" height="26" rx="7" />{@render linhas(42 + i * 14, 41 + i * 24, 30, 20)}</g>{/each}
      <rect class="folha" x="140" y="18" width="142" height="140" rx="12" />
      {#each [34, 60, 86, 112] as a, i (a)}<g class="cai" style:animation-delay="{500 + i * 300}ms"><circle class={i === 0 ? 'cor' : 'bloco'} cx="162" cy={a + 7} r="8" />{@render linhas(178, a, [70, 58, 78, 50][i]!, [44, 50, 36, 30][i]!)}</g>{/each}
    {:else}
      <g class="fala"><rect class="folha" x="74" y="22" width="172" height="44" rx="13" /><circle class="cor" cx="96" cy="44" r="10" />{@render linhas(114, 36, 104, 72)}</g>
      <g class="fala d3"><rect class="folha" x="98" y="76" width="172" height="44" rx="13" /><circle class="bloco" cx="120" cy="98" r="10" />{@render linhas(138, 90, 88, 104)}</g>
    {/if}
  </svg>
</div>

<style>
  .capa {
    position: relative;
    height: 100%;
    overflow: hidden;
    border-radius: inherit;
  }
  img {
    position: absolute;
    inset: -8px;
    width: calc(100% + 16px);
    height: calc(100% + 16px);
    max-width: none;
    object-fit: cover;
    translate: calc(var(--x) * -10px) calc(var(--y) * -8px);
    transition: translate 420ms var(--curva);
    animation: chega-foto 900ms var(--curva);
  }
  .cena {
    position: absolute;
    left: 50%;
    bottom: 0;
    width: 320px;
    height: 100%;
    max-width: 100%;
    translate: calc(-50% + var(--x) * 12px) calc(var(--y) * 6px);
    filter: drop-shadow(0 10px 18px rgb(20 20 22 / 0.2));
    transition: translate 420ms var(--curva);
    overflow: visible;
  }
  text {
    fill: var(--tinta-3);
    font-size: 9.5px;
    font-weight: 550;
    text-anchor: middle;
  }
  .grande {
    fill: var(--tinta-3);
    font-size: 17px;
    font-weight: 600;
    text-anchor: start;
  }
  .folha {
    fill: var(--papel);
  }
  .beira {
    stroke: var(--linha-forte);
  }
  .atras {
    opacity: 0.75;
  }
  .bloco {
    fill: var(--bandeja);
  }
  .barra,
  .t3 {
    fill: var(--linha-forte);
  }
  .t2 {
    fill: var(--tinta-3);
    opacity: 0.5;
  }
  .t1 {
    fill: var(--tinta);
  }
  .cor {
    fill: var(--cor);
  }
  .sobre {
    fill: var(--sobre-cor);
  }
  .fraco {
    opacity: 0.5;
  }
  .veio {
    fill: none;
    stroke: var(--papel);
    stroke-width: 4.4;
  }
  .fio {
    stroke: var(--linha);
    fill: none;
  }
  .risco {
    fill: none;
    stroke: var(--sobre-cor);
    stroke-width: 2.4;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .trava {
    fill: var(--nevoa);
  }
  .listra {
    stroke: var(--linha-forte);
    fill: none;
  }
  .base {
    fill: var(--linha-forte);
  }
  .caminho {
    fill: none;
    stroke: var(--papel);
    stroke-width: 3;
    stroke-linecap: round;
  }
  .vai,
  .tinta-viva {
    fill: none;
    stroke: var(--cor);
    stroke-width: 3;
    stroke-linecap: round;
    stroke-linejoin: round;
    stroke-dasharray: 1;
    animation: risca 1500ms 500ms var(--curva) backwards;
  }
  /* Cada miniatura conta a história uma vez e para. */
  .pousa {
    animation: pousa 1500ms 450ms var(--curva) backwards;
  }
  .desce {
    transform-origin: 0 44px;
    animation: desce 900ms 500ms var(--curva) backwards;
  }
  .chega,
  .cai {
    animation: cai 620ms 260ms var(--curva) backwards;
  }
  .escreve {
    animation: escreve 720ms 420ms var(--curva) backwards;
    clip-path: inset(0);
  }
  .fala {
    animation: cai 560ms 200ms var(--curva) backwards;
  }
  .d2 {
    animation-delay: 750ms;
  }
  .d3 {
    animation-delay: 1300ms;
  }
  .junta {
    animation: junta 1000ms 300ms var(--curva) backwards;
    --de: -44px;
  }
  .junta.outro {
    --de: 44px;
  }
  .certo {
    animation: brota 460ms 1500ms var(--curva) backwards;
  }
  .brota {
    animation: brota 420ms var(--curva) backwards;
  }
  .leque {
    transform-origin: 160px 170px;
    rotate: -6deg;
    animation: leque 800ms 200ms var(--curva) backwards;
  }
  .leque.outro {
    rotate: 6deg;
  }
  .enche {
    transform-origin: 88px 0;
    animation: enche 1300ms 500ms var(--curva) backwards;
  }
  .sobe-b {
    animation: ergue 800ms var(--curva) backwards;
  }
  .gota-c {
    transform-origin: 147px 69px;
    animation: brota 620ms 300ms var(--curva) backwards;
  }
  .voa {
    animation: voa 900ms var(--curva) backwards;
  }
  @keyframes chega-foto {
    from {
      transform: scale(1.12);
    }
  }
  @keyframes pousa {
    from {
      opacity: 0;
      transform: translate(74px, -48px) rotate(5deg) scale(1.12);
    }
    40% {
      opacity: 1;
      transform: translate(42px, -20px) rotate(4deg) scale(1.12);
    }
  }
  @keyframes desce {
    from {
      transform: scaleY(0);
    }
  }
  @keyframes cai {
    from {
      opacity: 0;
      transform: translateY(12px);
    }
  }
  @keyframes escreve {
    from {
      clip-path: inset(0 100% 0 0);
    }
  }
  @keyframes risca {
    from {
      stroke-dashoffset: 1;
    }
    to {
      stroke-dashoffset: 0;
    }
  }
  @keyframes junta {
    from {
      opacity: 0;
      transform: translateX(var(--de));
    }
  }
  @keyframes brota {
    from {
      opacity: 0;
      transform: scale(0.2);
    }
  }
  @keyframes leque {
    from {
      rotate: 0deg;
    }
  }
  @keyframes enche {
    from {
      transform: scaleX(0);
    }
  }
  @keyframes ergue {
    from {
      transform: scaleY(0);
    }
  }
  @keyframes voa {
    from {
      opacity: 0;
      transform: translateX(-46px);
    }
  }
</style>
