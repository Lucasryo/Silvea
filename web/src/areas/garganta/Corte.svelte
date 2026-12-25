<script lang="ts">
  import { LUGARES, lugarDe, ondePara, tempoDe } from './regra';

  /**
   * O rosto cortado ao meio, de perfil. Cada parte com nome se toca. Na prova, a gota desce no tempo da consistência: o
   * véu fecha o nariz, a laringe sobe, a epiglote tampa o ar, e ela para onde sobrou. Desenho nosso.
   */
  interface Props { marcados: Map<string, number>; vez: string | null; sobra: string | null; edita: boolean; onolha: (v: string | null) => void; ontoca: (v: string, el: Element) => void }
  const { marcados, vez, sobra, edita, onolha, ontoca }: Props = $props();
  const calmo = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const ROTAS = {
    esofago: 'M60 243C96 240 116 246 142 244C178 236 214 226 250 246C276 262 282 286 290 312C297 336 306 352 310 380C314 420 316 460 318 520',
    laringe: 'M60 243C96 240 116 246 142 244C178 236 214 226 250 246C272 262 278 284 284 304C296 330 296 348 288 362C278 380 270 392 268 404',
    nariz: 'M60 243C96 240 116 246 142 244C178 236 214 222 250 238C284 240 306 222 298 194C288 170 240 172 150 176',
  };
  let fio = $state<SVGPathElement>();
  let rota = $state<keyof typeof ROTAS>('esofago');
  /** Quanto já andou, de 0 a 1, e quanto a boca mastigou. `null` é a peça parada. */
  let t = $state<number | null>(null);
  let morde = $state(0);
  let quadro = 0;
  const ponto = $derived.by(() => { if (t === null || !fio) return null; const p = fio.getPointAtLength(fio.getTotalLength() * t); return { x: p.x, y: p.y }; });
  /** Sobe e desce entre dois momentos da descida, sem canto. */
  const onda = (de: number, ate: number): number => (t === null || t < de || t > ate ? 0 : Math.sin(((t - de) / (ate - de)) * Math.PI));
  const veu = $derived(rota === 'nariz' ? 0 : onda(0.22, 0.66));
  const sobe = $derived(onda(0.36, 0.78));
  const tampa = $derived(rota === 'laringe' ? onda(0.4, 0.8) * 0.35 : onda(0.4, 0.78));
  export function engole(nivel: number, para: string | null): void {
    cancelAnimationFrame(quadro);
    const fim = ondePara(para), tempo = tempoDe(nivel), comeca = performance.now();
    rota = fim.rota;
    if (calmo) return void (t = para ? fim.ate : null);
    const passo = (agora: number): void => {
      const foi = agora - comeca;
      if (foi < tempo.mastiga) {
        t = 0.2 + Math.sin(foi / 180) * 0.03;
        morde = (Math.sin(foi / 95) + 1) / 2;
      } else {
        morde = 0;
        const k = Math.min(1, (foi - tempo.mastiga) / tempo.desce);
        const de = tempo.mastiga ? 0.2 : 0;
        t = de + (fim.ate - de) * (k < 0.5 ? 2 * k * k : 1 - (-2 * k + 2) ** 2 / 2);
        if (k === 1) { t = para ? fim.ate : null; return; }
      }
      quadro = requestAnimationFrame(passo);
    };
    quadro = requestAnimationFrame(passo);
  }
  $effect(() => () => cancelAnimationFrame(quadro));
  const aria = (v: string): string => `${lugarDe(v).t}${marcados.has(v) ? `, ${marcados.get(v)} aberto` : ''}`;
</script>

{#snippet parte(v: string, d: string)}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <path {d} class={['parte', { vez: vez === v, tem: marcados.has(v), sobra: sobra === v }]} onpointerenter={() => onolha(v)} onpointerleave={() => onolha(null)} onclick={(e) => ontoca(v, e.currentTarget)} />
{/snippet}

<div class={['corte', { edita }]}>
  <svg viewBox="-96 62 660 464" role="group" aria-label="Corte da boca à garganta, de perfil">
    <defs>
      <!-- O corte se desfaz para cima e para trás: o que importa é da boca ao esôfago, e os nomes ficam fora dele.
           É um véu branco por cima, e não máscara: com máscara, celular simples apaga o que está em volta. -->
      <linearGradient id="g-tras" x1="0" x2="1" y1="0" y2="0"><stop offset="0" stop-color="var(--papel)" stop-opacity="0" /><stop offset="1" stop-color="var(--papel)" /></linearGradient>
      <linearGradient id="g-alto" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="var(--papel)" /><stop offset="1" stop-color="var(--papel)" stop-opacity="0" /></linearGradient>
      <clipPath id="g-ponta"><path d="M90 200h84v170h-84z" /></clipPath><clipPath id="g-dorso"><path d="M174 180h72v190h-72z" /></clipPath><clipPath id="g-base"><path d="M246 180h70v190h-70z" /></clipPath></defs>
    <!-- Cabeça e pescoço, com o crânio e a coluna só para situar -->
    <g>
      <path class="pele" d="M164 20C132 52 116 88 116 118C116 134 113 143 107 153C96 171 78 181 63 193C55 200 59 211 72 212C82 213 91 212 94 216C93 221 84 219 76 225C68 232 70 239 80 242C85 244 83 247 78 251C72 258 76 267 86 271C93 275 92 282 88 290C80 306 82 326 98 337C114 347 144 346 172 351C200 356 216 366 219 384C221 398 213 408 215 422C221 452 226 482 227 540H440V20Z" />
      <path class="osso" d="M160 62c60-26 170-30 222 30 28 34 30 72 12 100-20 14-46 6-60-6-22-10-46-12-70-14-34-4-64-10-90-18-20-24-26-66-14-92Z" />
      {#each [206, 246, 286, 326, 366, 406, 446, 486] as y, i (y)}<rect class="osso" x={344 + Math.abs(i - 3) * 2.5} {y} width="42" height="32" rx="7" />{/each}
    </g>
    <g class="veu-branco"><rect x="354" y="62" width="58" height="464" fill="url(#g-tras)" /><rect x="411.5" y="62" width="60" height="464" fill="var(--papel)" /><rect x="0" y="62" width="412" height="74" fill="url(#g-alto)" /></g>
    <!-- O vazio por onde passam o ar e a comida -->
    <path class="vazio" d="M80 204c14-26 40-50 70-52 50-2 108 6 146 18 22 8 30 24 32 46 4 40 6 90 4 134 0 20-2 32-4 44l-2 132h-20l-6-120-14-18-10 20-2 118h-46l4-116c4-30 14-46 22-66l-8-46-110-40-52-6-2-8 50-4 104-24c-50 8-110 12-140 6Z" />
    <path class="vazio" d="M84 240c40-8 70-28 120-26 40 2 70 16 86 46l-10 60-70-40-120-30Z" />
    {@render parte('nariz', 'M88 200c14-22 34-38 62-40 48-2 100 4 134 14 8 6 8 16 2 22-60-4-120 4-176 12-12 0-22-2-22-8Z')}
    <path class="fio" d="M128 172c36-10 86-8 126 2M122 190c42-10 90-8 138-2" />
    {@render parte('faringe', 'M296 172c24 8 34 24 36 48 4 44 4 92 0 136 0 14-2 24-4 34h-14c-2-30-6-54-14-76-4-34 0-56-2-84 4-20 4-38-2-58Z')}
    {@render parte('esofago', 'M306 392h22c0 44 0 90 2 134h-22c0-44 0-90-2-134Z')}
    <!-- Boca -->
    {@render parte('palato_duro', 'M110 218c36-10 74-16 116-15 5 4 5 10 0 13-40-1-76 6-114 14-6-2-6-8-2-12Z')}
    <g style:transform="rotate({-34 * veu}deg)" class="veu">{@render parte('palato_mole', 'M224 203c26 1 48 12 62 34 8 12 10 24 4 32-6 4-12-2-14-10-10-24-28-40-52-43-5-3-5-10 0-13Z')}</g>
    <g style:transform="translateY({morde * 7}px)">
      <path class="chao" d="M112 296c40 14 80 24 118 34l22 24c-40 4-90-4-126-14-20-8-22-30-14-44Z" />
      <!-- A língua é uma só: as três partes são a mesma forma, cortada. -->
      {#each [['lingua_ponta', 'g-ponta'], ['lingua_dorso', 'g-dorso'], ['lingua_base', 'g-base']] as const as [v, corte] (v)}<g clip-path="url(#{corte})">{@render parte(v, 'M124 262c0-14 18-18 38-18 34-4 66-16 92 0 24 16 28 46 24 74-4 22-14 34-30 34-34-6-72-20-100-46-14-14-24-28-24-44Z')}</g>{/each}
      <path class="fio" d="M174 243v66M246 240v112" />
      {@render parte('mandibula', 'M104 296c14-8 30 0 36 14 6 16 0 30-14 32-16 0-26-10-28-24 0-10 0-18 6-22Z')}
      {@render parte('dentes', 'M106 264h15l-2 22c-2 6-8 6-10 0Z')}
      {@render parte('labios', 'M86 246c-8 2-14 7-12 13 2 7 12 9 20 13 8-4 10-18 4-24-3-3-8-3-12-2Z')}
    </g>
    {@render parte('labios', 'M88 217c-10 4-20 9-20 16 0 6 10 8 18 10 8 0 12-6 13-14 1-8-4-12-11-12Z')}
    {@render parte('dentes', 'M105 226h16l-3 21c-2 7-9 7-11 0Z')}
    <!-- Laringe, que sobe inteira ao engolir -->
    <g style:transform="translateY({-16 * sobe}px)">
      <g style:transform="rotate({52 * tampa}deg)" class="tampa">{@render parte('epiglote', 'M270 366c2-22 8-42 20-54 7-3 12 2 10 10-6 16-12 30-18 48-4 4-10 2-12-4Z')}</g>
      {@render parte('laringe', 'M226 372c14-10 36-10 44-4l22 8c10 8 12 22 10 34l-6 24h-62c-10-18-14-42-8-62Z')}
      <path class="corda" d="M240 402l28 5-28 6M296 402l-26 5 26 6" />
      <circle class="osso" cx="238" cy="358" r="8" />
    </g>
    <path class="anel" d="M236 444h56M236 462h56M237 480h56M238 498h56M239 516h56" />
    <!-- Bochecha: não aparece no corte, e por isso é só um contorno -->
    {@render parte('bochecha', 'M128 262c10-3 18 4 18 12s-8 14-17 11-12-20-1-23Z')}
    <path bind:this={fio} class="rota" d={ROTAS[rota]} />
    {#if sobra && t === null}{const p = $derived(lugarDe(sobra).em)}<circle class="gota parada" cx={p[0]} cy={p[1]} r="8" />{/if}
    {#if ponto}<circle class={['gota', { fora: rota !== 'esofago' && t! > 0.6 }]} cx={ponto.x} cy={ponto.y} r={8 + morde * 2} />{/if}
    {#each LUGARES as l (l.v)}
      <g class={['nome', { vez: vez === l.v, tem: marcados.has(l.v) }]}>
        <path d="M{l.lado === 'e' ? 32 : 424} {l.y - 4}L{l.em[0]} {l.em[1]}" /><circle cx={l.em[0]} cy={l.em[1]} r="2.6" />
      </g>
    {/each}
    {#each LUGARES as l (l.v)}
      <g class={['nome', { vez: vez === l.v, tem: marcados.has(l.v) }]} role="button" tabindex="0" aria-label={aria(l.v)} onpointerenter={() => onolha(l.v)} onpointerleave={() => onolha(null)} onfocus={() => onolha(l.v)} onblur={() => onolha(null)} onclick={(e) => ontoca(l.v, e.currentTarget)} onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); ontoca(l.v, e.currentTarget); } }}>
        <rect x={l.lado === 'e' ? -96 : 424} y={l.y - 18} width={l.lado === 'e' ? 126 : 140} height="28" rx="7" /><text x={l.lado === 'e' ? 26 : 430} y={l.y} text-anchor={l.lado === 'e' ? 'end' : 'start'}>{l.t.split(' e ')[0]}</text>
      </g>
    {/each}
  </svg>
  <p class="diz" aria-live="polite">{vez ? lugarDe(vez).t : ''}</p>
</div>

<style>
  .corte {
    position: relative;
    overflow: hidden;
  }
  svg {
    display: block;
    width: 100%;
    max-height: 600px;
  }
  .pele {
    fill: var(--desenho, #fbfbfa);
    stroke: var(--fio-3, #8b8d90);
    stroke-width: 1.6;
  }
  .osso {
    fill: var(--feito-suave);
    stroke: var(--fio, #e0e0dc);
    stroke-width: 1.2;
  }
  .vazio {
    fill: var(--fio, #dfdfdb);
  }
  .veu-branco {
    pointer-events: none;
  }
  .chao {
    fill: var(--desenho-2, #efefec);
  }
  .fio,
  .anel {
    fill: none;
    stroke: var(--fio, #c9c9c4);
    stroke-width: 1.4;
    stroke-linecap: round;
    pointer-events: none;
  }
  .anel {
    stroke: var(--fio-2, #b9b9b4);
    stroke-width: 5;
  }
  .corda {
    fill: var(--tinta-3);
    pointer-events: none;
  }
  .parte {
    fill: var(--papel);
    stroke: var(--tinta-3);
    stroke-width: 1.5;
    stroke-linejoin: round;
    transition: fill 180ms var(--curva);
  }
  .edita .parte {
    cursor: pointer;
  }
  .parte.tem {
    fill: color-mix(in srgb, var(--cor) 38%, var(--papel));
  }
  .parte.vez {
    fill: color-mix(in srgb, var(--cor) 62%, var(--papel));
  }
  .parte.sobra {
    fill: var(--cor);
  }
  .veu {
    transform-origin: 226px 210px;
  }
  .tampa {
    transform-origin: 274px 368px;
  }
  .rota {
    fill: none;
  }
  .gota {
    fill: var(--cor);
    stroke: var(--papel);
    stroke-width: 2;
    pointer-events: none;
  }
  .gota.fora {
    fill: var(--atencao);
  }
  .parada {
    animation: surge 220ms;
  }
  .nome path {
    fill: none;
    stroke: var(--fio, #c9c9c4);
    stroke-width: 1;
    pointer-events: none;
  }
  .nome circle {
    fill: var(--tinta-3);
    pointer-events: none;
  }
  .nome rect {
    fill: transparent;
  }
  .nome text {
    font-size: 14px;
    fill: var(--tinta-2);
  }
  .nome[role] {
    cursor: pointer;
    outline: none;
  }
  .nome.tem text,
  .nome.vez text {
    fill: var(--tinta);
    font-weight: 600;
  }
  .nome.vez path {
    stroke: var(--tinta);
  }
  .nome.vez rect {
    fill: var(--suave);
  }
  .nome:focus-visible rect {
    stroke: var(--tinta);
    stroke-width: 2;
  }
  .diz {
    display: none;
  }
  @container corte (max-width: 520px) {
    svg {
      width: 148%;
      margin-left: -20%;
    }
    .nome {
      display: none;
    }
    .diz {
      display: block;
      min-height: 22px;
      margin-top: 6px;
      color: var(--tinta-2);
      font-size: 13px;
      text-align: center;
    }
  }
</style>
