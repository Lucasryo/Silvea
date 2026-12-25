<script lang="ts">
  import { le, pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { uuid7 } from '../../nucleo/id';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCheio, diaCurto, partes } from '../../nucleo/tempo';
  import { primeiro } from '../../nucleo/texto';
  import type { Id } from '../../nucleo/tipos';
  import Osso from '../../pecas/novas/Osso.svelte';
  import { emPalavras, LACOS, lePessoa, lugar, traco, type DiaDoMapa, type Mapa, type MapaGuardado, type TipoLaco } from './regra';

  /**
   * Quem está em volta da pessoa, desenhado por quem ouve. Escreve-se uma linha por gente, arrasta-se para o lugar, e o traço
   * de cada laço diz como é a relação sem precisar de cor. A linha do tempo mostra o desenho mudar de uma sessão para outra.
   */
  interface Props { paciente: Id; nome: string; leitura: boolean; onmudou?: () => void }
  const { paciente, nome, leitura, onmudou }: Props = $props();
  const EU = 'eu';
  const R = 27;
  let g = $state.raw<MapaGuardado | null>(null);
  let m = $state<Mapa>({ pessoas: [], lacos: [] });
  let nota = $state('');
  let dias = $state.raw<DiaDoMapa[]>([]);
  /** Dia de antes que está à vista. Vazio é o de agora, que se mexe. */
  let dia = $state('');
  let deAntes = $state.raw<Mapa | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let sujo = $state(false);
  let linha = $state('');
  let eleita = $state('');
  let L = $state(720);
  const A = $derived(Math.max(380, Math.min(560, L * 0.72)));
  const pode = $derived(!leitura && sessao.pode('EditarProntuario'));
  const mexe = $derived(pode && !dia);
  const visto = $derived(deAntes ?? m);
  const ela = $derived(primeiro(nome));
  const outros = $derived(g?.mapas.filter((x) => !x.minha) ?? []);

  async function busca(): Promise<void> {
    try {
      const x = await le<MapaGuardado>(`/pacientes/${paciente}/relacoes`);
      g = x;
      m = { pessoas: x.pessoas.length ? x.pessoas : [{ id: EU, nome: ela, papel: null, geracao: 0, idade: null, falecida: false, x: 0.5, y: 0.5 }], lacos: x.lacos };
      nota = x.nota ?? '';
      sujo = false;
      erro = '';
      dias = x.id ? (await le<{ itens: DiaDoMapa[] }>(`/pacientes/${paciente}/relacoes/versoes`)).itens.slice().reverse() : [];
    } catch (e) {
      erro = recado(e);
    }
  }
  void busca();
  async function ve(d: string): Promise<void> {
    eleita = '';
    if (!d || d === dias.at(-1)?.dia) return void ((dia = ''), (deAntes = null));
    try {
      deAntes = await le<Mapa>(`/pacientes/${paciente}/relacoes/versoes/${d}`);
      dia = d;
    } catch (e) {
      erro = recado(e);
    }
  }
  async function guarda(): Promise<void> {
    indo = true;
    erro = '';
    try {
      g = await pede<MapaGuardado>('PUT', `/pacientes/${paciente}/relacoes`, { versao: g!.versao, pessoas: m.pessoas, lacos: m.lacos, nota: nota.trim() || null }, { repete: true });
      sujo = false;
      avisos.mostra('Mapa guardado');
      onmudou?.();
      dias = (await le<{ itens: DiaDoMapa[] }>(`/pacientes/${paciente}/relacoes/versoes`)).itens.slice().reverse();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  const lida = $derived(lePessoa(linha));
  function poe(e: SubmitEvent): void {
    e.preventDefault();
    if (!lida || !mexe) return;
    const { tipo, ...p } = lida;
    const id = uuid7();
    m.pessoas.push({ ...p, nome: p.nome.slice(0, 40), id, ...lugar(m, p.geracao) });
    // Em pai ou mãe e filho, quem vem primeiro é o mais velho.
    m.lacos.push(p.geracao > 0 && tipo === 'filho' ? { de: EU, para: id, tipo, nota: null } : { de: id, para: EU, tipo, nota: null });
    linha = '';
    sujo = true;
  }
  /** Arrastar anda; soltar no mesmo lugar escolhe. Com uma pessoa escolhida, tocar em outra liga as duas. */
  let leva: { id: string; x: number; y: number; foi: boolean } | null = null;
  function pega(e: PointerEvent, id: string): void {
    leva = { id, x: e.clientX, y: e.clientY, foi: false };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function anda(e: PointerEvent): void {
    if (!leva || !mexe) return;
    if (!leva.foi && Math.hypot(e.clientX - leva.x, e.clientY - leva.y) < 5) return;
    leva.foi = true;
    const p = m.pessoas.find((x) => x.id === leva!.id)!;
    p.x = prende(p.x + (e.clientX - leva.x) / L, 0.05);
    p.y = prende(p.y + (e.clientY - leva.y) / A, 0.09);
    leva.x = e.clientX;
    leva.y = e.clientY;
    sujo = true;
  }
  const prende = (v: number, b: number): number => Math.min(1 - b, Math.max(b, v));
  function solta(): void {
    const id = leva?.foi === false ? leva.id : '';
    leva = null;
    if (id) escolhe(id);
  }
  function escolhe(id: string): void {
    if (eleita && eleita !== id && mexe && ligando) {
      if (!entre(eleita, id)) m.lacos.push({ de: eleita, para: id, tipo: 'proximo', nota: null });
      ligando = false;
      sujo = true;
      return;
    }
    eleita = eleita === id ? '' : id;
    ligando = false;
  }
  let ligando = $state(false);
  const entre = (a: string, b: string): boolean => m.lacos.some((l) => (l.de === a && l.para === b) || (l.de === b && l.para === a));
  function tecla(e: KeyboardEvent, id: string): void {
    const d = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    if (e.key === 'Enter' || e.key === ' ') escolhe(id);
    else if (e.key === 'Escape' && eleita) {
      eleita = '';
      e.stopPropagation();
    } else if (d && mexe) {
      const p = m.pessoas.find((x) => x.id === id)!;
      p.x = prende(p.x + d[0]! * 0.02, 0.05);
      p.y = prende(p.y + d[1]! * 0.03, 0.09);
      sujo = true;
    } else return;
    e.preventDefault();
  }
  const quem = $derived(visto.pessoas.find((p) => p.id === eleita));
  const dele = $derived(visto.lacos.filter((l) => l.de === eleita || l.para === eleita));
  const nomeDe = (id: string): string => visto.pessoas.find((p) => p.id === id)?.nome ?? '';
  function tira(id: string): void {
    m.pessoas = m.pessoas.filter((p) => p.id !== id);
    m.lacos = m.lacos.filter((l) => l.de !== id && l.para !== id);
    eleita = '';
    sujo = true;
  }
  const px = (p: { x: number; y: number }): { x: number; y: number } => ({ x: p.x * L, y: p.y * A });
  const TIPOS = Object.keys(LACOS) as TipoLaco[];
  const usados = $derived(TIPOS.filter((t) => visto.lacos.some((l) => l.tipo === t)));
</script>

{#if erro && !g}<p class="erro" role="alert">{erro}</p><button class="bt" onclick={busca}>Tentar de novo</button>
{:else if !g}<Osso n={1} alto={380} />
{:else}
  <header class="linha larga quebra">
    <div><h2>Quem está em volta</h2><p class="apoio">Só você abre. Não vai para o prontuário, o papel nem a busca.</p></div>
    {#if pode && (sujo || g.versao)}<button class="bt tinta" disabled={!sujo || indo} onclick={guarda}>{sujo ? 'Guardar o mapa' : 'Guardado'}</button>{/if}
  </header>
  {#if mexe}
    <form class="uma" onsubmit={poe}><input bind:value={linha} data-foco aria-label="Uma pessoa por linha" maxlength="120" autocomplete="off" placeholder="mãe Rosa, 61, próxima" /><button class="bt" disabled={!lida}>Pôr</button></form>
    {#if lida && linha.trim().length > 2}<p class="leu surge" aria-live="polite"><b>{lida.nome}</b>{lida.papel ? `, ${lida.papel}` : ''}{lida.idade !== null ? `, ${lida.idade} anos` : ''}{lida.falecida ? ', falecida' : ''}. {LACOS[lida.tipo].nome}.</p>{/if}
  {/if}
  <div class={['com', { aberta: quem }]}>
    <div class={['mesa', { mexe, ligando }]} bind:clientWidth={L} style:height="{A}px">
      <svg width={L} height={A} aria-hidden="true">
        {#each visto.lacos as l (`${l.de}/${l.para}/${l.tipo}`)}
          {const a = $derived(visto.pessoas.find((p) => p.id === l.de))}{const b = $derived(visto.pessoas.find((p) => p.id === l.para))}
          {#if a && b}<path class={[l.tipo, { forte: eleita === l.de || eleita === l.para }]} d={traco(l.tipo, px(a), px(b), R)} />{/if}
        {/each}
      </svg>
      {#each visto.pessoas as p, i (p.id)}
        <button class={['gente', { eu: p.id === EU, foi: p.falecida, eleita: eleita === p.id }]} style:transform="translate({(p.x * L).toFixed(1)}px, {(p.y * A).toFixed(1)}px)" style:--i={i} aria-pressed={eleita === p.id}
          aria-label="{p.nome}{p.papel ? `, ${p.papel}` : ''}{p.idade !== null ? `, ${p.idade} anos` : ''}{p.falecida ? ', falecida' : ''}" onpointerdown={(e) => pega(e, p.id)} onpointermove={anda} onpointerup={solta} onpointercancel={() => (leva = null)} onkeydown={(e) => tecla(e, p.id)}>
          <i>{p.idade ?? p.nome[0]}</i><span><b>{p.nome}</b>{#if p.papel}<small>{p.papel}</small>{/if}</span>
        </button>
      {/each}
      {#if visto.pessoas.length < 2 && mexe}<p class="dica">Escreva alguém ali em cima. Depois, arraste para o lugar.</p>{/if}
    </div>
    {#if quem}
      <aside class="surge">
        <header class="linha larga"><b>{quem.nome}</b><button class="bt solto" onclick={() => (eleita = '')}>Fechar</button></header>
        {#if mexe}
          {const p = $derived(m.pessoas.find((x) => x.id === eleita)!)}
          <label class="campo"><span>Nome</span><input class="entrada" maxlength="40" bind:value={p.nome} oninput={() => (sujo = true)} /></label>
          <div class="par"><label class="campo"><span>Quem é</span><input class="entrada" maxlength="40" value={p.papel ?? ''} oninput={(e) => { p.papel = e.currentTarget.value || null; sujo = true; }} /></label>
            <label class="campo"><span>Idade</span><input class="entrada" inputmode="numeric" maxlength="3" value={p.idade ?? ''} oninput={(e) => { const n = Number(e.currentTarget.value); p.idade = e.currentTarget.value && n <= 130 ? n : null; sujo = true; }} /></label></div>
        {/if}
        {#each dele as l (`${l.de}/${l.para}/${l.tipo}`)}
          <div class="laco"><span>Com {nomeDe(l.de === eleita ? l.para : l.de)}</span>
            {#if mexe}<div class="linha"><select class="entrada cresce" aria-label="Como é com {nomeDe(l.de === eleita ? l.para : l.de)}" value={l.tipo} onchange={(e) => { l.tipo = e.currentTarget.value as TipoLaco; sujo = true; }}>{#each TIPOS as t (t)}<option value={t}>{LACOS[t].nome}</option>{/each}</select><button class="bt solto" onclick={() => { m.lacos = m.lacos.filter((x) => x !== l); sujo = true; }}>Tirar</button></div>
              <input class="entrada" aria-label="Nota deste laço" maxlength="200" placeholder="Uma nota, se quiser" value={l.nota ?? ''} oninput={(e) => { l.nota = e.currentTarget.value || null; sujo = true; }} />
            {:else}<b>{LACOS[l.tipo].nome}</b>{#if l.nota}<small>{l.nota}</small>{/if}{/if}</div>
        {/each}
        {#if mexe}<div class="linha quebra"><button class="bt" aria-pressed={ligando} onclick={() => (ligando = !ligando)}>{ligando ? 'Toque em outra pessoa' : 'Ligar a alguém'}</button>
          {#if eleita !== EU}<button class="bt solto" onclick={() => { m.pessoas.find((x) => x.id === eleita)!.falecida = !quem.falecida; sujo = true; }}>{quem.falecida ? 'Está viva' : 'Já faleceu'}</button><button class="bt solto" onclick={() => tira(eleita)}>Tirar do mapa</button>{/if}</div>{/if}
      </aside>
    {/if}
  </div>
  {#if usados.length}<ul class="legenda">{#each usados as t (t)}<li><svg width="44" height="18" aria-hidden="true"><path class={t} d={traco(t, { x: -4, y: 9 }, { x: 48, y: 9 }, 2)} /></svg>{LACOS[t].nome}</li>{/each}</ul>{/if}
  <ul class="so-leitor">{#each emPalavras(visto, ela) as f (f)}<li>{f}</li>{/each}</ul>
  {#if dias.length > 1}
    <div class="tempo"><span>O desenho em cada dia</span><div role="group" aria-label="O desenho em cada dia">{#each dias as d, i (d.dia)}{const agora = $derived(i === dias.length - 1)}<button aria-pressed={dia ? dia === d.dia : agora} onclick={() => ve(d.dia)}>{agora ? 'Agora' : diaCurto(d.dia)}</button>{/each}</div>{#if dia}<p class="apoio surge">Como estava em {diaCheio(dia)}. Só para ver.</p>{/if}</div>
  {/if}
  {#if mexe}<label class="campo"><span>O que você percebe</span><textarea class="entrada" rows="2" maxlength="2000" bind:value={nota} oninput={() => (sujo = true)}></textarea></label>{:else if nota && !dia}<p class="nota">{nota}</p>{/if}
  {#if outros.length}<p class="miudo">{outros.map((x) => `${x.de.nome} também tem um mapa, de ${diaCurto(partes(x.quando, sessao.fuso).dia)}`).join('. ')}. O conteúdo não aparece aqui.</p>{/if}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
{/if}

<style>
  .uma {
    display: flex;
    gap: 6px;
    margin-top: 12px;
    padding: 5px 5px 5px 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
  }
  .uma:focus-within {
    border-color: var(--cor);
    box-shadow: 0 0 0 3px var(--suave);
  }
  .uma input {
    flex: 1;
    min-width: 0;
    min-height: var(--alvo);
    border: 0;
    outline: 0;
    background: none;
    font-size: max(var(--campo), 15px);
  }
  .leu {
    padding: 6px 0 0 14px;
    color: var(--tinta-2);
  }
  .com {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 14px;
    margin: 12px 0;
  }
  .com.aberta {
    grid-template-columns: minmax(0, 1fr) 264px;
  }
  .mesa {
    position: relative;
    overflow: hidden;
    border-radius: var(--r-g);
    background: radial-gradient(circle at 1px 1px, var(--linha) 1px, transparent 1.4px) 0 0 / 22px 22px, var(--nevoa);
  }
  .mesa svg {
    position: absolute;
    inset: 0;
  }
  path {
    fill: none;
    stroke: var(--tinta-3);
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
    transition: d 520ms var(--curva), stroke 200ms;
  }
  .mexe path {
    transition: stroke 200ms;
  }
  .casal,
  .separado {
    stroke-width: 3.4;
  }
  .distante {
    stroke-dasharray: 1 8;
    stroke-width: 2.4;
  }
  .conflito,
  .rompido {
    stroke: var(--tinta);
  }
  .forte {
    stroke: var(--link);
  }
  .gente {
    position: absolute;
    left: 0;
    top: 0;
    width: 54px;
    height: 54px;
    margin: -27px 0 0 -27px;
    transition: transform 520ms var(--curva);
    touch-action: none;
    outline: 0;
  }
  .mexe .gente {
    cursor: grab;
    transition: none;
  }
  .gente i {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    border: 1.5px solid var(--tinta-2);
    border-radius: 50%;
    background: var(--papel);
    font-style: normal;
    font-weight: 600;
    animation: nasce 320ms calc(var(--i) * 30ms) var(--curva) backwards;
    transition: border-color 200ms, box-shadow 200ms;
  }
  .eu i {
    border-color: var(--cor);
    border-radius: 50% 50% 50% 50% / 60% 60% 42% 42%;
    background: var(--cor);
    color: var(--sobre-cor);
  }
  .foi i {
    border-style: dashed;
    color: var(--tinta-3);
  }
  .gente:hover i {
    box-shadow: 0 4px 14px -4px rgb(20 20 22 / 0.25);
  }
  .eleita i,
  .gente:focus-visible i {
    border-color: var(--cor);
    box-shadow: 0 0 0 4px rgb(249 181 43 / 0.35);
  }
  .ligando .gente:not(.eleita) i {
    border-color: var(--cor);
  }
  .gente span {
    position: absolute;
    top: 58px;
    left: 27px;
    width: max-content;
    max-width: 130px;
    translate: -50% 0;
    padding: 1px 6px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--nevoa) 92%, transparent);
    line-height: 1.25;
    text-align: center;
  }
  .gente b,
  .gente small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .gente b {
    font-size: 13.5px;
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12px;
  }
  @keyframes nasce {
    from {
      scale: 0.4;
      opacity: 0;
    }
  }
  .dica {
    position: absolute;
    left: 16px;
    right: 16px;
    bottom: 16px;
    color: var(--tinta-2);
    text-align: center;
  }
  aside {
    display: grid;
    gap: 12px;
    align-content: start;
  }
  .par {
    display: grid;
    grid-template-columns: 1fr 76px;
    gap: 8px;
  }
  .laco {
    display: grid;
    gap: 6px;
    padding-top: 10px;
    border-top: 1px solid var(--linha);
  }
  .laco > span {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .legenda {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 18px;
    margin-bottom: 12px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .legenda li {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .tempo {
    margin-bottom: 14px;
  }
  .tempo > span {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .tempo > div {
    display: flex;
    overflow-x: auto;
    margin-top: 2px;
    padding-top: 8px;
    background: linear-gradient(var(--linha-forte), var(--linha-forte)) 0 8px / 100% 2px no-repeat;
  }
  .tempo button {
    position: relative;
    flex: 1;
    min-width: 64px;
    padding: 12px 4px 6px;
    color: var(--tinta-2);
    font-size: 13px;
    text-align: center;
  }
  .tempo button::before {
    content: '';
    position: absolute;
    top: 1px;
    left: 50%;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--linha-forte);
    translate: -50% -50%;
    transition: background-color 200ms, scale 260ms var(--curva);
  }
  .tempo [aria-pressed='true'] {
    color: var(--tinta);
    font-weight: 600;
  }
  .tempo [aria-pressed='true']::before {
    background: var(--cor);
    scale: 1.5;
  }
  .nota {
    white-space: pre-line;
  }
  @media (max-width: 900px) {
    .com.aberta {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
