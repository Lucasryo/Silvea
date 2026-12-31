<script lang="ts">
  import type { Snippet } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { alta } from '../nucleo/tempo';
  import type { Ver } from './previa';

  /**
   * A tela vazia que ensina: um desenho vivo do que ela vai ser e um botão que dá o primeiro passo. O desenho nasce em
   * silhueta, sem número nenhum. "Ver com exemplo" escreve nomes inventados só dentro dele, com a palavra Exemplo à
   * vista: nada disso toca em dado, busca ou conta.
   */
  interface Props { ver: Ver; titulo: string; texto: string; botao?: string | undefined; onfaz?: ((e: MouseEvent) => void) | undefined; children?: Snippet }
  const { ver, titulo, texto, botao, onfaz, children }: Props = $props();
  let exemplo = $state(false);
  const gente = $derived(pal.bicho ? ['Pipoca', 'Thor', 'Mel', 'Luna'] : ['Célia Duarte', 'Raul Pimenta', 'Ivo Santana', 'Nair Coelho']);
  const curto = (i: number): string => gente[i]!.split(' ')[0]!;
  const HORAS = ['09:00', '10:00', '11:00', '14:00'];
  /** As barras do mês: sobem devagar, como mês que começa. */
  const MES = [14, 20, 17, 30, 26, 38, 34, 46, 52, 47, 60, 66];
  const PONTOS = [0, 1, 0, 2, 1, 0, 3, 1, 2, 0, 1, 3, 2, 1];
</script>

<!-- Uma palavra do desenho: traço enquanto é silhueta, letra quando é exemplo. -->
{#snippet t(x: number, y: number, w: number, escrito: string, forte = false, fim = false)}
  {#if exemplo}<text x={fim ? x + w : x} {y} text-anchor={fim ? 'end' : 'start'} class={['surge', { forte }]}>{escrito}</text>
  {:else}<rect {x} y={y - 7} width={w} height="6" rx="3" class={forte ? 'risco' : 'fio'} />{/if}
{/snippet}
{#snippet papel(x: number, y: number, w: number, h: number)}<rect {x} {y} width={w} height={h} rx="7" class="papel" />{/snippet}

{#snippet agenda()}
  {#each [0, 1, 2, 3] as i (i)}{@render t(14, 45 + i * 40, 22, HORAS[i]!)}<path class="linha" d="M50 {42 + i * 40}H352" />{/each}
  {#each [0, 1, 2] as c (c)}{@render t(56 + c * 102, 24, 46, (pal.sozinho ? ['Segunda', 'Terça', 'Quarta'] : ['Marina', 'Davi', 'Paula'])[c]!, true)}<rect x={50 + c * 102} y="32" width="28" height="3" rx="1.5" fill="var(--pasta-{c + 1})" />{/each}
  {#each [[0, 46, 34, 1], [1, 86, 52, 2], [2, 46, 52, 3], [0, 126, 34, 3], [2, 126, 34, 0], [1, 146, 42, 1]] as [c, y, h, g], i (i)}<g class="entra" style:--i={i}>{@render papel(50 + c! * 102, y!, 96, h!)}<rect x={50 + c! * 102} y={y! + 5} width="3" height={h! - 10} rx="1.5" fill="var(--pasta-{c! + 1})" />{@render t(60 + c! * 102, y! + 20, 50, curto(g!), true)}</g>{/each}
  <g class="cai"><rect x="152" y="46" width="96" height="34" rx="7" class="ambar" />{@render t(162, 66, 44, curto(0), true)}</g>
{/snippet}

{#snippet hoje()}
  <path class="linha" d="M30 34V182" />
  {#each [0, 1, 2, 3] as i (i)}<g class="entra" style:--i={i}><circle cx="30" cy={42 + i * 42} r={i === 1 ? 6 : 4} class={i === 1 ? 'ambar pulsa' : i ? 'vago' : 'cheio'} />{@render papel(46, 24 + i * 42, 184, 35)}{@render t(58, 45 + i * 42, 28, HORAS[i]!)}{@render t(100, 45 + i * 42, 78, gente[i]!, true)}{#if i === 1}<rect x="194" y="33.5" width="28" height="16" rx="8" class="ambar" transform="translate(0 42)" />{/if}</g>{/each}
  <g class="entra" style:--i="4">{@render papel(244, 24, 106, 70)}{@render t(256, 45, 46, 'Na clínica')}<text x="256" y="80" class="grande">{exemplo ? 3 : ''}</text>{#if !exemplo}<rect x="256" y="62" width="26" height="16" rx="5" class="risco" />{/if}</g>
  <g class="entra" style:--i="5">{@render papel(244, 104, 106, 82)}{@render t(256, 125, 46, 'Esperam você')}{#each [0, 1] as i (i)}<circle cx="260" cy={145 + i * 22} r="4" class="fio" />{@render t(272, 148 + i * 22, 58, ['Assinar 2', 'Ligar para 1'][i]!)}{/each}</g>
{/snippet}

{#snippet pacientes()}
  {@render t(18, 26, 40, pal.Uns, true)}{@render t(250, 26, 44, 'Próximo')}
  {#each [1, 2, 3] as g, i (i)}<g class="desce" style:--i={i}><path class="linha" d="M14 {114 + i * 36}H346" /><circle cx="28" cy={96 + i * 36} r="10" class="fio" />{#if exemplo}<text x="28" y={99.5 + i * 36} text-anchor="middle" class="mini">{curto(g)[0]}</text>{/if}{@render t(48, 100 + i * 36, 82, gente[g]!, true)}{@render t(160, 100 + i * 36, 60, pal.bicho ? ['Rita Lemos', 'Caio Brandt', 'Rita Lemos'][i]! : '(11) 90000')}{@render t(250, 100 + i * 36, 52, ['hoje, 10:00', 'terça', 'dia 28'][i]!)}</g>{/each}
  <g class="chega"><rect x="10" y="36" width="340" height="36" rx="8" class="claro" /><circle cx="28" cy="54" r="10" class="ambar" />{#if exemplo}<text x="28" y="57.5" text-anchor="middle" class="mini">{curto(0)[0]}</text>{/if}{@render t(48, 58, 82, gente[0]!, true)}{@render t(160, 58, 60, pal.bicho ? 'Dora Assis' : '(11) 90000')}{@render t(250, 58, 52, 'hoje, 9:00')}</g>
{/snippet}

{#snippet atendimento()}
  {@render papel(14, 14, 214, 172)}<circle cx="36" cy="36" r="10" class="fio" />{@render t(54, 40, 84, gente[0]!, true)}
  {#each [[180, 0], [164, 1], [186, 2], [112, 3]] as [w, i] (i)}{#if exemplo}<text x="26" y={72 + i! * 22} class="escreve" style:--i={i}>{[pal.bicho ? 'Come melhor desde a última' : 'Dorme melhor desde a última', `${pal.ato}. Segue o que foi`, 'combinado e volta em trinta', 'dias, ou antes se precisar.'][i!]}</text>{:else}<rect x="26" y={65 + i! * 22} width={w} height="6" rx="3" class="fio escreve" style:--i={i} />{/if}{/each}
  <rect class="cursor" x={exemplo ? 154 : 142} y="126" width="2" height="16" rx="1" />
  {#each ['O que mudou', 'Da última vez', 'Combinado'] as q, i (q)}<g class="entra" style:--i={i + 1}>{@render papel(242, 14 + i * 60, 106, 52)}{@render t(254, 34 + i * 60, 54, q, true)}{@render t(254, 52 + i * 60, 78, [pal.bicho ? 'Come bem' : 'Dorme bem', 'há 30 dias', 'Volta em 30 dias'][i]!)}</g>{/each}
{/snippet}

{#snippet mes(linha: boolean)}
  {@render t(18, 26, 60, 'Entrou', true)}{#if exemplo}<text x="18" y="52" class="grande surge">R$ 8.420</text>{:else}<rect x="18" y="38" width="92" height="15" rx="5" class="risco" />{/if}
  {@render t(262, 26, 40, 'Saiu')}{@render t(262, 48, 58, 'R$ 2.150', true)}
  <path class="linha" d="M14 172H346" />
  {#each MES as h, i (i)}<rect x={20 + i * 27} y={172 - h * 1.5} width="17" height={h * 1.5} rx="3" class={['sobe-barra', i === MES.length - 1 ? 'ambar' : 'agua']} style:--i={i} />{/each}
  {#if linha}<path class="traco" pathLength="1" d="M28 150L82 142L136 126L190 100L244 92L298 70L332 62" /><circle cx="332" cy="62" r="4.5" class="ambar pulsa" />{/if}
  {#each [0, 4, 8, 11] as i (i)}{@render t(20 + i * 27, 190, 14, String(i * 2 + 2))}{/each}
{/snippet}

{#snippet relatorios()}
  {@render papel(14, 12, 214, 178)}{@render t(28, 34, 92, 'Quem veio no mês', true)}
  {#each [0, 1, 2, 3, 4] as i (i)}<g class="entra" style:--i={i}>{@render t(28, 62 + i * 26, 60, ['Primeira vez', 'Voltou', 'Faltou', 'Remarcou', 'Encaixe'][i]!)}<rect x="112" y={54 + i * 26} width="68" height="8" rx="4" class="fio" /><rect x="112" y={54 + i * 26} width={[42, 64, 12, 20, 9][i]} height="8" rx="4" class={['enche', i === 1 ? 'ambar' : 'agua']} style:--i={i} />{@render t(192, 62 + i * 26, 20, ['21', '34', '5', '9', '4'][i]!, true, true)}</g>{/each}
  {@render papel(244, 12, 106, 82)}<circle cx="297" cy="53" r="25" class="rosca" /><circle cx="297" cy="53" r="25" class="rosca volta" pathLength="1" />{#if exemplo}<text x="297" y="57" text-anchor="middle" class="forte surge">87%</text>{/if}
  {@render papel(244, 106, 106, 84)}{@render t(256, 127, 50, 'Por semana')}<path class="traco" pathLength="1" d="M256 172L278 162L300 166L322 148L338 142" />
{/snippet}

{#snippet estoque()}
  {@render t(18, 26, 40, 'Item', true)}{@render t(136, 26, 56, 'Até quando')}
  <path class="prazo" d="M232 36V188" />
  {#each [0.94, 0.3, 0.72, 0.52] as v, i (i)}<g class="entra" style:--i={i}>{@render t(18, 58 + i * 37, [70, 54, 80, 62][i]!, ['Luvas', 'Gaze', 'Álcool 70%', 'Seringas'][i]!, true)}<rect x="136" y={48 + i * 37} width="160" height="12" rx="6" class="fio" /><rect x="136" y={48 + i * 37} width={160 * v} height="12" rx="6" class={['gasta', i === 1 ? 'pouco' : 'ambar']} style:--i={i} />{@render t(308, 58 + i * 37, 36, ['12 jan', '26 dez', '4 jan', '30 dez'][i]!)}</g>{/each}
{/snippet}

{#snippet orcamentos()}
  {#each ['Enviado', 'Pensando', 'Fechou'] as c, i (c)}<rect x={12 + i * 114} y="12" width="108" height="178" rx="10" class="coluna" />{@render t(24 + i * 114, 32, 44, c, true)}{/each}
  {#each [[0, 42, 1], [0, 92, 2], [1, 92, 3], [2, 92, 1]] as [c, y, g], i (i)}<g class="entra" style:--i={i}>{@render papel(18 + c! * 114, y!, 96, 42)}{@render t(28 + c! * 114, y! + 18, 54, curto(g!), true)}{@render t(28 + c! * 114, y! + 33, 38, ['R$ 640', 'R$ 280', 'R$ 1.200', 'R$ 640'][i]!)}</g>{/each}
  <g class="anda"><rect x="132" y="42" width="96" height="42" rx="7" class="ambar" />{@render t(142, 60, 54, curto(0), true)}{@render t(142, 75, 38, 'R$ 860')}</g>
{/snippet}

{#snippet documentos()}
  {#each [2, 1] as i (i)}<rect x={76 + i * 9} y={10 + i * 5} width="172" height="180" rx="8" class="papel" opacity={1 - i * 0.3} />{/each}
  {@render papel(76, 10, 172, 180)}{@render t(94, 36, 86, 'Declaração', true)}
  {#each [136, 128, 140, 84] as w, i (i)}<g class="escreve" style:--i={i}>{@render t(94, 62 + i * 18, w, ['Declaro que', `${gente[0]} esteve`, 'aqui hoje, das 09:00', 'às 09:50.'][i]!)}</g>{/each}
  <path class="linha" d="M94 164H190" /><path class="assina" pathLength="1" d="M100 158C108 134 114 138 112 154C110 166 122 146 128 146C134 146 126 160 134 158C142 156 144 142 150 146C156 150 148 160 160 156C168 153 172 148 184 150" />
  <g class="entra selo" style:--i="6"><rect x="206" y="138" width="78" height="26" rx="13" class="ambar" />{@render t(222, 155, 46, 'Assinado', true)}</g>
{/snippet}

{#snippet retorno()}
  {@render t(18, 26, 92, 'Quem voltou', true)}{#if exemplo}<text x="18" y="52" class="grande surge">17 pessoas</text>{:else}<rect x="18" y="38" width="76" height="15" rx="5" class="risco" />{/if}
  <path class="area" d="M26 172C100 168 130 142 190 122S300 80 338 66V172Z" /><path class="traco" pathLength="1" d="M26 172C100 168 130 142 190 122S300 80 338 66" />
  {#each PONTOS as p, i (i)}{#each { length: p }, k}<circle cx={30 + i * 23.5} cy={164 - k * 13} r="4.5" class={['pinga', i === 11 ? 'ambar' : 'cheio']} style:--i={i + k} />{/each}{/each}
  <path class="linha" d="M14 172H346" />{#each [0, 4, 8, 12] as i (i)}{@render t(24 + i * 23.5, 190, 14, String(i * 2 + 1))}{/each}
{/snippet}

<section class="previa sobe">
  <div class="cabe">
    <div class="diz">
      <h2>{titulo}</h2>
      <p>{texto}</p>
      {@render children?.()}
      {#if botao && onfaz}<button class="bt tinta" onclick={onfaz}>{botao}</button>{/if}
    </div>
    <div class="quadro">
      <svg viewBox="0 0 360 200" aria-hidden="true">
        {#if ver === 'agenda'}{@render agenda()}{:else if ver === 'hoje'}{@render hoje()}{:else if ver === 'pacientes'}{@render pacientes()}{:else if ver === 'atendimento'}{@render atendimento()}
        {:else if ver === 'caixa'}{@render mes(false)}{:else if ver === 'direcao'}{@render mes(true)}{:else if ver === 'relatorios'}{@render relatorios()}{:else if ver === 'estoque'}{@render estoque()}
        {:else if ver === 'orcamentos'}{@render orcamentos()}{:else if ver === 'documentos'}{@render documentos()}{:else}{@render retorno()}{/if}
      </svg>
      <div class="pe"><span role="status">{#if exemplo}<b class="surge">Exemplo</b>{:else}{alta('é assim que vai ficar')}{/if}</span><button class="bt solto" aria-pressed={exemplo} onclick={() => (exemplo = !exemplo)}>{exemplo ? 'Tirar o exemplo' : 'Ver com exemplo'}</button></div>
    </div>
  </div>
</section>

<style>
  /* Um botão âmbar só: com a prévia na tela, o da faixa espera em branco. */
  :global(body:has(.previa) .faixa > .bt.tinta) {
    border-color: var(--linha-forte);
    background: var(--papel);
    color: var(--tinta);
  }
  .previa {
    container: previa / inline-size;
  }
  .cabe {
    display: grid;
    grid-template-columns: minmax(0, 340px) minmax(0, 560px);
    align-items: center;
    justify-content: center;
    gap: clamp(28px, 6cqw, 72px);
    padding: clamp(12px, 4vh, 44px) 0;
  }
  .diz {
    display: grid;
    justify-items: start;
    gap: 10px;
  }
  h2 {
    font-size: 23px;
    letter-spacing: -0.028em;
    line-height: 1.22;
    text-wrap: balance;
  }
  .diz p {
    color: var(--tinta-2);
    font-size: 15px;
    line-height: 1.5;
  }
  .diz .tinta {
    min-height: var(--alvo-g);
    margin-top: 8px;
    padding-inline: 22px;
  }
  .quadro {
    overflow: hidden;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  svg {
    display: block;
    width: 100%;
    padding: 6px;
  }
  .pe {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 4px 6px 4px 16px;
    border-top: 1px solid var(--linha);
    background: var(--papel);
    color: var(--tinta-2);
    font-size: 13px;
  }
  .pe b {
    display: inline-block;
    padding: 2px 9px;
    border-radius: 99px;
    background: var(--suave);
    color: var(--tinta);
    font-weight: 600;
  }
  text {
    fill: var(--tinta-2);
    font-size: 10.5px;
  }
  text.forte {
    fill: var(--tinta);
    font-weight: 600;
  }
  text.grande {
    fill: var(--tinta);
    font-size: 21px;
    font-weight: 600;
    letter-spacing: -0.03em;
  }
  text.mini {
    fill: var(--tinta);
    font-size: 9.5px;
    font-weight: 600;
  }
  .papel {
    fill: var(--papel);
    stroke: var(--linha);
  }
  .coluna {
    fill: var(--bandeja);
  }
  .fio {
    fill: var(--linha);
  }
  .risco,
  .vago {
    fill: var(--linha-forte);
  }
  .cheio {
    fill: var(--feito);
  }
  .linha {
    fill: none;
    stroke: var(--linha);
  }
  .ambar {
    fill: var(--cor);
  }
  .claro {
    fill: var(--suave);
  }
  .agua {
    fill: color-mix(in srgb, var(--cor) 38%, var(--papel));
  }
  .area {
    fill: color-mix(in srgb, var(--cor) 16%, transparent);
  }
  .pouco {
    fill: var(--atencao);
  }
  /* Em cima da gota, a silhueta escurece para continuar à vista. */
  .cai rect:not(.ambar),
  .anda rect:not(.ambar),
  .selo rect:not(.ambar) {
    fill: rgb(29 22 8 / 0.42);
  }
  .cai text,
  .anda text,
  .selo text {
    fill: var(--sobre-cor);
  }
  .traco,
  .assina,
  .rosca {
    fill: none;
    stroke: var(--cor);
    stroke-width: 2.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .assina {
    stroke: var(--tinta);
    stroke-width: 1.8;
  }
  .rosca {
    stroke: var(--linha);
    stroke-width: 9;
  }
  .rosca.volta {
    stroke: var(--cor);
    stroke-dasharray: 0.87 1;
    rotate: -90deg;
    transform-origin: 297px 53px;
    animation: desenha 900ms var(--curva) 200ms backwards;
  }
  .prazo {
    stroke: var(--tinta-3);
    stroke-dasharray: 3 4;
  }
  .cursor {
    fill: var(--cor);
    animation: pisca 1.1s steps(2) infinite;
  }

  /* O que já estava entra em cascata, uma vez. */
  .entra {
    animation: entra 460ms var(--curva) calc(var(--i) * 60ms) backwards;
  }
  .sobe-barra {
    transform-box: fill-box;
    transform-origin: 50% 100%;
    animation: cresce 620ms var(--curva) calc(var(--i) * 45ms) backwards;
  }
  .enche {
    transform-box: fill-box;
    transform-origin: 0 50%;
    animation: enche 700ms var(--curva) calc(var(--i) * 80ms) backwards;
  }
  .pinga {
    transform-box: fill-box;
    transform-origin: 50% 50%;
    animation: pinga 480ms var(--curva) calc(var(--i) * 55ms) backwards;
  }
  .traco,
  .assina {
    stroke-dasharray: 1;
    animation: desenha 1100ms var(--curva) 300ms backwards;
  }
  /* Um só elemento continua vivo: o que a pessoa vai fazer agora, de novo e de novo. */
  .cai {
    animation: cai 5.5s var(--curva) 500ms infinite backwards;
  }
  .chega {
    animation: cai 5.5s var(--curva) 500ms infinite backwards;
  }
  .desce {
    animation: desce 5.5s var(--curva) 500ms infinite backwards;
  }
  .anda {
    animation: anda 6.5s var(--curva) 500ms infinite backwards;
  }
  .escreve {
    animation: escreve 6.5s linear infinite;
    animation-delay: calc(var(--i) * 420ms);
  }
  .gasta {
    transform-box: fill-box;
    transform-origin: 0 50%;
    animation: gasta 7s ease-in-out infinite alternate;
  }
  .pulsa {
    transform-box: fill-box;
    transform-origin: 50% 50%;
    animation: pulsa 2.4s ease-in-out infinite;
  }
  @keyframes entra {
    from {
      opacity: 0;
      translate: 0 8px;
    }
  }
  @keyframes cresce {
    from {
      scale: 1 0;
    }
  }
  @keyframes enche {
    from {
      scale: 0 1;
    }
  }
  @keyframes pinga {
    from {
      opacity: 0;
      translate: 0 -60px;
    }
  }
  @keyframes desenha {
    from {
      stroke-dashoffset: 1;
    }
  }
  @keyframes cai {
    0% {
      opacity: 0;
      translate: 0 -26px;
    }
    12%,
    88% {
      opacity: 1;
      translate: 0 0;
    }
    100% {
      opacity: 0;
      translate: 0 0;
    }
  }
  @keyframes desce {
    0% {
      translate: 0 -36px;
    }
    12%,
    88% {
      translate: 0 0;
    }
    100% {
      translate: 0 -36px;
    }
  }
  @keyframes anda {
    0%,
    30% {
      translate: 0 0;
    }
    45%,
    88% {
      opacity: 1;
      translate: 114px 0;
    }
    96% {
      opacity: 0;
      translate: 114px 0;
    }
    97% {
      opacity: 0;
      translate: 0 0;
    }
  }
  @keyframes escreve {
    0% {
      clip-path: inset(-4px 100% -4px 0);
    }
    8%,
    100% {
      clip-path: inset(-4px -20px -4px 0);
    }
  }
  @keyframes gasta {
    from {
      scale: 1 1;
    }
    to {
      scale: 0.86 1;
    }
  }
  @keyframes pulsa {
    50% {
      scale: 1.28;
    }
  }
  @keyframes pisca {
    50% {
      opacity: 0;
    }
  }
  @container previa (max-width: 700px) {
    .cabe {
      grid-template-columns: minmax(0, 520px);
      gap: 20px;
      padding: 4px 0 12px;
    }
    h2 {
      font-size: 20px;
    }
    .diz .tinta {
      width: 100%;
    }
  }
</style>
