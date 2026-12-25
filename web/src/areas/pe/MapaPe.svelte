<script lang="ts">
  import { onMount } from 'svelte';
  import { vigia } from '../../dinheiro/fonte.svelte';
  import { le, recado } from '../../nucleo/api';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { alta, diaCurto, partes } from '../../nucleo/tempo';
  import { plural } from '../../nucleo/texto';
  import type { Id } from '../../nucleo/tipos';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Segmento from '../../pecas/Segmento.svelte';
  import { faltaOuFaz } from '../tempo';
  import Pe from './Pe.svelte';
  import PopAchado from './PopAchado.svelte';
  import { ladosDe, ALTO, faixa, LARGO, nomeDe, numera, onde, raioDe, voltou, type Achado, type Lado, type Vista } from './regra';

  /** A planta e o dorso dos dois pés. Um toque marca; o que sarou fica em cinza, no lugar, para se ver quando volta. */
  interface Props { paciente: Id; nome: string; atendimento: Id | null; leitura: boolean; onmudou?: () => void }
  const { paciente, nome, atendimento, leitura, onmudou = () => {} }: Props = $props();
  let l = $state.raw<Achado[] | null>(null);
  let erro = $state('');
  let vista = $state<Vista>('planta');
  let pop = $state.raw<{ a: Achado | null; ponto: { lado: Lado; vista: Vista; x: number; y: number }; de: Origem } | null>(null);
  let olha = $state('');
  let mira = $state.raw<{ lado: Lado; vista: Vista; x: number; y: number } | null>(null);
  const edita = $derived(!leitura && sessao.pode('EditarProntuario'));
  const busca = (): Promise<void> => le<{ itens: Achado[] }>(`/pacientes/${paciente}/pes`).then((r) => { l = r.itens; erro = ''; }, (e: unknown) => void (erro = recado(e)));
  onMount(() => {
    void busca();
    return vigia(['pe'], () => void busca());
  });
  const todos = $derived(numera(l ?? []));
  const abertos = $derived(todos.filter((x) => x.a.situacao === 'aberto'));
  const VISTAS: { v: Vista; t: string }[] = [{ v: 'planta', t: 'Planta' }, { v: 'dorso', t: 'Dorso' }];
  const conta = (v: Vista): number => abertos.filter((x) => x.a.vista === v).length;
  const de = $derived(Math.min(...(l ?? []).map((a) => Date.parse(a.quando)), sessao.agora - 28 * 86_400_000));
  const origem = (el: Element, x: number, y: number): Origem => { const r = el.getBoundingClientRect(); return { x: r.left + x * r.width - 12, y: r.top + y * r.height - 12, w: 24, h: 24 }; };
  function poe(el: Element, lado: Lado, v: Vista, x: number, y: number): void {
    if (!edita) return;
    const r4 = (n: number): number => Math.round(Math.max(0, Math.min(1, n)) * 1e4) / 1e4;
    pop = { a: null, ponto: { lado, vista: v, x: r4(x), y: r4(y) }, de: origem(el, x, y) };
  }
  function toca(e: MouseEvent, lado: Lado, v: Vista): void {
    const el = e.currentTarget as HTMLElement, r = el.getBoundingClientRect();
    poe(el, lado, v, (e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height);
  }
  const abre = (a: Achado, el: Element): void => void (pop = { a, ponto: a, de: origemDe(el) });
  /** Pelo teclado, uma mira anda no pé: setas movem, Enter marca. */
  function tecla(e: KeyboardEvent, lado: Lado, v: Vista): void {
    if (!edita || e.target !== e.currentTarget) return;
    const d = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    const m = mira?.lado === lado && mira.vista === v ? mira : { lado, vista: v, x: 0.5, y: 0.5 };
    const c = (n: number): number => Math.max(0, Math.min(1, n));
    if (d) mira = { ...m, x: c(m.x + d[0]! * (e.shiftKey ? 0.06 : 0.02)), y: c(m.y + d[1]! * (e.shiftKey ? 0.04 : 0.01)) };
    else if (e.key === 'Enter' || e.key === ' ') poe(e.currentTarget as HTMLElement, lado, v, m.x, m.y);
    else return;
    e.preventDefault();
  }
  function pronto(a: Achado): void {
    l = [...(l ?? []).filter((x) => x.id !== a.id), a];
    olha = a.id;
    vista = a.vista;
    onmudou();
  }
</script>

{#if erro && !l}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>
{:else if !l}<Osso n={5} alto={60} />
{:else}
  <div class="mapa">
    <div class="pes">
      <div class="troca"><Segmento nome="Lado do pé" opcoes={VISTAS.map((x) => ({ v: x.v, t: conta(x.v) ? `${x.t}, ${conta(x.v)}` : x.t }))} valor={vista} onmuda={(v) => (vista = v)} cheio /></div>
      <div class="vistas">
        {#each VISTAS as q (q.v)}
          <section class={['vista', { fora: vista !== q.v }]} aria-label={q.t}><h3>{q.t}</h3>
            <div class="par">
              {#each ladosDe(q.v) as lado (lado)}
                <figure>
                  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_click_events_have_key_events, a11y_no_static_element_interactions, a11y_no_noninteractive_element_interactions -->
                  <div class={['pe', { edita }]} role="group" tabindex={edita ? 0 : undefined} aria-label="{q.t} do pé {lado}{edita ? '. Setas movem a mira, Enter marca' : ''}" onclick={(e) => toca(e, lado, q.v)} onkeydown={(e) => tecla(e, lado, q.v)} onblur={() => (mira = null)}>
                    <svg viewBox="0 0 {LARGO} {ALTO}"><Pe {lado} vista={q.v} />
                      {#each todos.filter((x) => x.a.lado === lado && x.a.vista === q.v && x.a.tamanho_mm) as x (x.a.id)}<circle class={['mancha', { sarou: x.a.situacao !== 'aberto' }]} cx={x.a.x * LARGO} cy={x.a.y * ALTO} r={raioDe(x.a.tamanho_mm)} />{/each}</svg>
                    {#each todos.filter((x) => x.a.lado === lado && x.a.vista === q.v).reverse() as x (x.a.id)}
                      <button type="button" class={['marca', { sarou: x.a.situacao !== 'aberto', olha: olha === x.a.id }]} style:left="{x.a.x * 100}%" style:top="{x.a.y * 100}%" aria-label="{x.n}, {nomeDe(x.a.tipo)} {onde(x.a)}{x.a.situacao === 'aberto' ? '' : ', sarou'}" onpointerenter={() => (olha = x.a.id)} onpointerleave={() => (olha = '')} onclick={(e) => { e.stopPropagation(); abre(x.a, e.currentTarget); }}><span>{x.n}</span></button>{/each}
                    {#if mira?.lado === lado && mira.vista === q.v}<i class="mira" style:left="{mira.x * 100}%" style:top="{mira.y * 100}%"></i>{/if}
                    {#if pop && !pop.a && pop.ponto.lado === lado && pop.ponto.vista === q.v}<i class="mira posta" style:left="{pop.ponto.x * 100}%" style:top="{pop.ponto.y * 100}%"></i>{/if}
                  </div><figcaption>{alta(lado)}</figcaption>
                </figure>{/each}
            </div></section>{/each}
      </div>
    </div>
    <div class="lista">
      <div class="linha larga"><h3>{abertos.length ? plural(abertos.length, 'achado aberto', 'achados abertos') : todos.length ? 'Nada aberto' : `Os pés de ${nome.split(' ')[0]} estão limpos aqui`}</h3>{#if todos.length}<span class="miudo">{diaCurto(partes(de, sessao.fuso).dia)} até hoje</span>{/if}</div>
      {#if !todos.length}<p class="apoio">{edita ? 'Toque no desenho, no lugar do que você viu. A planta é vista por baixo, com o pé direito à esquerda, como a pessoa sentada à sua frente mostra.' : 'Ninguém marcou nada no mapa.'}</p>{/if}
      <ol>{#each todos as x (x.a.id)}{const f = $derived(faixa(x.a, de, sessao.agora))}{const sarou = $derived(x.a.situacao !== 'aberto')}
        <li><button class={{ sarou, olha: olha === x.a.id }} onpointerenter={() => (olha = x.a.id)} onpointerleave={() => (olha = '')} onfocus={() => (olha = x.a.id)} onclick={(e) => { vista = x.a.vista; abre(x.a, e.currentTarget); }}>
          <span class="n">{x.n}</span>
          <span class="cresce"><b>{nomeDe(x.a.tipo)}{x.a.tamanho_mm ? `, ${x.a.tamanho_mm} mm` : ''}</b><small>{alta(onde(x.a))}</small>
            <span class="tempo" aria-hidden="true"><i style:left="{f.x * 100}%" style:width="{f.w * 100}%"></i></span></span>
          <span class="quando">{sarou ? `sarou ${faltaOuFaz(partes(x.a.resolvido_em ?? x.a.quando, sessao.fuso).dia, sessao.hoje)}` : faltaOuFaz(partes(x.a.quando, sessao.fuso).dia, sessao.hoje)}{#if voltou(x.a, l)}<small>voltou no mesmo lugar</small>{/if}</span></button></li>{/each}</ol>
    </div>
  </div>
{/if}
{#if pop}{#key pop}<PopAchado {paciente} {atendimento} a={pop.a} ponto={pop.ponto} todos={l ?? []} {edita} de={pop.de} onfecha={() => (pop = null)} onpronto={pronto} />{/key}{/if}

<style>
  .mapa {
    container: mapa / inline-size;
    display: grid;
    gap: 22px;
  }
  .vistas,
  .par {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .vistas {
    gap: 32px;
  }
  .troca {
    display: none;
  }
  h3 {
    font-size: 14px;
  }
  .vista h3 {
    margin-bottom: 8px;
  }
  .pe {
    position: relative;
    border-radius: var(--r);
  }
  .pe.edita {
    cursor: crosshair;
    touch-action: manipulation;
  }
  svg {
    display: block;
    width: 100%;
  }
  figcaption {
    margin-top: 6px;
    color: var(--tinta-2);
    font-size: 13px;
    text-align: center;
  }
  .mancha {
    fill: rgb(249 181 43 / 0.28);
    stroke: var(--cor-funda);
    stroke-width: 1;
  }
  .mancha.sarou {
    fill: none;
    stroke: var(--linha-forte);
    stroke-dasharray: 3 3;
  }
  .marca {
    position: absolute;
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    transform: translate(-50%, -50%);
  }
  .marca span,
  .n {
    display: grid;
    place-items: center;
    min-width: 22px;
    height: 22px;
    border: 1px solid var(--tinta);
    border-radius: 11px;
    background: var(--tinta);
    color: var(--papel);
    font-size: 12px;
    font-weight: 600;
    line-height: 1;
    transition: transform 200ms var(--curva), background-color 160ms;
  }
  .marca span {
    box-shadow: 0 0 0 2px var(--papel);
  }
  .marca.sarou span,
  .sarou .n {
    border-color: var(--linha-forte);
    background: var(--papel);
    color: var(--tinta-3);
  }
  .marca.olha span,
  .olha .n {
    border-color: var(--cor);
    background: var(--cor);
    color: var(--sobre-cor);
  }
  .marca.olha span {
    transform: scale(1.18);
  }
  .mira {
    position: absolute;
    width: 22px;
    height: 22px;
    border: 2px solid var(--cor);
    border-radius: 50%;
    background: rgb(249 181 43 / 0.3);
    transform: translate(-50%, -50%);
    pointer-events: none;
  }
  .posta {
    animation: cai 280ms var(--curva);
  }
  @keyframes cai {
    from {
      transform: translate(-50%, -50%) scale(2.4);
      opacity: 0;
    }
  }
  .lista ol {
    margin-top: 8px;
  }
  li button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 60px;
    padding: 9px 8px;
    border-top: 1px solid var(--linha);
  }
  li button.olha {
    background: var(--nevoa);
  }
  .n {
    flex: none;
  }
  li b {
    font-weight: 600;
  }
  li .sarou b {
    color: var(--tinta-2);
    font-weight: 500;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .quando {
    flex: 0 0 112px;
    color: var(--tinta-2);
    font-size: 13px;
    text-align: right;
  }
  .tempo {
    position: relative;
    display: block;
    height: 4px;
    margin-top: 7px;
    border-radius: 4px;
    background: var(--bandeja);
  }
  .tempo i {
    position: absolute;
    top: 0;
    bottom: 0;
    min-width: 4px;
    border-radius: 4px;
    background: var(--cor);
  }
  .sarou .tempo i {
    background: var(--fio-2, #b9bab8);
  }
  @container mapa (min-width: 1000px) {
    .vistas {
      max-width: 920px;
    }
  }
  @media (pointer: coarse) {
    .marca {
      width: 44px;
      height: 44px;
    }
  }
  @media (max-width: 760px) {
    .troca {
      display: block;
      margin-bottom: 14px;
    }
    .vistas {
      grid-template-columns: minmax(0, 1fr);
    }
    .vista h3 {
      display: none;
    }
    .vista.fora {
      display: none;
    }
    .par {
      gap: 18px;
    }
  }
</style>
