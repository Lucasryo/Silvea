<script lang="ts">
  import { onMount } from 'svelte';
  import { flip } from 'svelte/animate';
  import { prefersReducedMotion } from 'svelte/motion';
  import { especie } from '../areas/dados';
  import PopBox from '../areas/internacao/PopBox.svelte';
  import PopInterna from '../areas/internacao/PopInterna.svelte';
  import { andou, diz, emOrdem, falta, RESPIRO, ronda, tempo, voltas } from '../areas/internacao/regra';
  import type { Cuidado, Internado } from '../areas/tipos';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { ErroApi, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { horaDe } from '../nucleo/tempo';
  import { lista } from '../nucleo/texto';
  import type { Instante } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';

  /**
   * O mural dos boxes. Cada cuidado enche até a hora dele, e o que passou da hora vai para o começo.
   * Em cima, a ronda: as próximas horas numa régua só, para juntar numa volta o que cai perto.
   */
  let l = $state.raw<Internado[] | null>(null);
  let boxes = $state.raw<string[]>([]);
  let erro = $state('');
  /** O relógio é o do servidor: um tablet com a hora errada não pode atrasar um cuidado. */
  let desvio = $state(0);
  let indo = $state<string[]>([]);
  let vez = $state('');
  let pop = $state.raw<{ q: 'interna'; box: string; de: Origem } | { q: 'box' | 'muda'; id: string; cuidado: string; de: Origem } | null>(null);
  const edita = sessao.pode('EditarProntuario');
  /** Quem cuida do box marca o que fez: a enfermagem checa sem escrever no prontuário. */
  const cuida = edita || sessao.pode('ChecarInfusao');
  let respira = $state(false);
  const HORAS = 12;
  async function busca(): Promise<void> {
    try {
      const r = await le<{ agora: Instante; itens: Internado[]; boxes: string[] }>('/internacao');
      desvio = Date.parse(r.agora) - sessao.agora;
      l = r.itens;
      boxes = r.boxes;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => {
    void busca();
    return vigia(['internacao'], () => void busca());
  });
  const agora = $derived(sessao.agora + desvio);
  const mural = $derived(emOrdem(l ?? []));
  const livres = $derived(boxes.filter((b) => !mural.some((x) => x.box === b)).sort((a, b) => a.localeCompare(b, 'pt', { numeric: true })));
  const atrasados = $derived(mural.reduce((t, x) => t + x.cuidados.filter((c) => falta(c, agora) < 0).length, 0));
  const paradas = $derived(voltas(ronda(mural, agora, HORAS)));
  const horas = $derived(Array.from({ length: HORAS / 2 + 1 }, (_, i) => { const t = new Date(Math.ceil(agora / 7_200_000) * 7_200_000 + i * 7_200_000).getTime(); return { t, h: (t - agora) / 3_600_000 }; }).filter((x) => x.h <= HORAS - 0.7));
  const proxima = $derived(paradas.find((v) => v.h > 0));
  async function fiz(x: Internado, c: Cuidado): Promise<void> {
    if (respira || indo.includes(c.id)) return;
    indo = [...indo, c.id];
    respira = true;
    setTimeout(() => (respira = false), RESPIRO);
    navigator.vibrate?.(20);
    try {
      const n = await pede<Internado>('POST', `/internacao/${x.id}/cuidados/${c.id}/fiz`, { id: uuid7() }, { repete: true });
      l = l!.map((y) => (y.id === n.id ? n : y));
    } catch (e) {
      avisos.ruim(recado(e));
      if (e instanceof ErroApi && e.status === 409) void busca();
    }
    indo = indo.filter((q) => q !== c.id);
  }
  const abre = $derived(pop && pop.q !== 'interna' ? mural.find((x) => x.id === (pop as { id: string }).id) : undefined);
</script>

<h1 class="so-leitor">Internação</h1>
<div class="pagina pilha">
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
  {#if !l}{#if !erro}<Osso n={4} alto={120} />{/if}
  {:else}
    <section class="bandeja">
      <header><span role="status">{#if !mural.length}Ninguém internado{:else}{mural.length === 1 ? '1 internado' : `${mural.length} internados`}{#if atrasados}, <b class="passou">{atrasados === 1 ? '1 cuidado atrasado' : `${atrasados} cuidados atrasados`}</b>{:else if proxima}. Próxima volta {diz(Math.round(proxima.h * 60))}{/if}{/if}</span>{#if edita}<button class="bt tinta" onclick={(e) => (pop = { q: 'interna', box: livres[0] ?? '', de: origemDe(e) })}>Internar</button>{/if}</header>
      {#if mural.length}<div class="miolo ronda" role="group" aria-label="Próximas {HORAS} horas">
        <div class="trilho">
          {#each horas as h (h.t)}<span class="hora" style:left="{(h.h / HORAS) * 100}%">{horaDe(h.t, sessao.fuso)}</span>{/each}
          {#each paradas as v (v.p[0]!.internado + v.p[0]!.texto + Math.round(v.h * 4))}
            <button class={['parada', { passou: v.h === 0 && atrasados, vez: v.p.some((p) => p.internado === vez) }]} style:left="{(v.h / HORAS) * 100}%" style:--n={Math.min(4, v.p.length)} aria-label="{v.h === 0 ? 'Agora' : horaDe(agora + v.h * 3_600_000, sessao.fuso)}: {v.p.map((p) => `${p.quem}, ${p.texto}`).join('; ')}" onpointerenter={() => (vez = v.p[0]!.internado)} onpointerleave={() => (vez = '')} onfocus={() => (vez = v.p[0]!.internado)} onblur={() => (vez = '')} onclick={() => document.getElementById(`box-${v.p[0]!.internado}`)?.scrollIntoView({ block: 'center', behavior: prefersReducedMotion.current ? 'auto' : 'smooth' })}><i></i>
              <span class={['balao', { fim: v.h > HORAS * 0.7 }]}><b>{v.h === 0 ? 'Agora' : horaDe(agora + v.h * 3_600_000, sessao.fuso)}</b>{#each v.p.slice(0, 6) as p, i (i)}<small>{p.box}. {p.quem}: {p.texto.toLowerCase()}</small>{/each}</span></button>
          {/each}
        </div>
      </div>{/if}
    </section>
    {#if !mural.length && !livres.length}<div class="vazia"><h2>Aqui fica o mural dos boxes</h2><p class="apoio">Cada animal com o próximo cuidado e o tempo que falta. Um toque marca como feito.</p></div>{/if}
    <ul class="mural">
      {#each mural as x, i (x.id)}
        {const pior = $derived(x.cuidados[0] ? falta(x.cuidados[0], agora) : 1)}
        <li id="box-{x.id}" class={['box sobe', { passou: pior < 0, vez: vez === x.id }]} style:--i={i} animate:flip={{ duration: prefersReducedMotion.current ? 0 : 420 }}>
          <button class="quem" onclick={(e) => (pop = { q: 'box', id: x.id, cuidado: '', de: origemDe(e) })}><span class="nb">{x.box}</span><b>{x.paciente.nome}</b>{#if x.paciente.alergias?.length}<span class="alergia"><Icone nome="alerta" />Alergia: {lista(x.paciente.alergias)}</span>{/if}<small>{especie(x.paciente.especie)}, de {x.paciente.tutor.nome}. {tempo(Math.round((agora - Date.parse(x.desde)) / 60_000))} aqui</small>{#if x.motivo}<small class="motivo">{x.motivo}</small>{/if}</button>
          <div class="cuidados">
            {#each x.cuidados as c (c.id)}{const f = $derived(falta(c, agora))}
              <div class={['c', { passou: f < 0, indo: indo.includes(c.id), cita: c.alergia }]} animate:flip={{ duration: prefersReducedMotion.current ? 0 : 420 }}>
                <button class="oque" onclick={(e) => (pop = { q: 'box', id: x.id, cuidado: c.id, de: origemDe(e) })}><span>{c.texto}</span>{#if c.alergia}<strong>{x.paciente.nome} tem alergia a {lista(c.alergia)}</strong>{/if}<small>{horaDe(c.proximo, sessao.fuso)}{c.ultimo ? `. ${c.ultimo.por.split(' ').slice(0, 2).join(' ')} fez ${horaDe(c.ultimo.quando, sessao.fuso)}` : `, a cada ${c.a_cada_h} h`}</small></button>
                <b class="t">{diz(f)}</b>
                {#if cuida && c.alergia}<button class="bt" aria-label="Conferir a alergia: {c.texto}, {x.paciente.nome}" onclick={(e) => (pop = { q: 'box', id: x.id, cuidado: c.id, de: origemDe(e) })}>Conferir</button>
                {:else if cuida}<button class={['bt', { tinta: f < 0 }]} disabled={respira || indo.includes(c.id)} aria-label="Fiz: {c.texto}, {x.paciente.nome}" onclick={() => fiz(x, c)}>Fiz</button>{/if}
                <span class="nivel" aria-hidden="true"><i style:transform="scaleX({andou(c, agora)})"></i></span>
              </div>
            {:else}<p class="apoio">Sem cuidado marcado.{#if edita} <button class="bt link" onclick={(e) => (pop = { q: 'muda', id: x.id, cuidado: '', de: origemDe(e) })}>Pôr cuidados</button>{/if}</p>{/each}
          </div>
        </li>
      {/each}
      {#each livres as b (b)}<li class="livre"><span><b>{b}</b><small>livre</small></span>{#if edita}<button class="bt solto" aria-label="Internar em {b}" onclick={(e) => (pop = { q: 'interna', box: b, de: origemDe(e) })}>Internar</button>{/if}</li>{/each}
    </ul>
  {/if}
</div>

{#if pop?.q === 'interna'}<PopInterna box={pop.box} {livres} de={pop.de} onfecha={() => (pop = null)} onpronto={(x) => { avisos.mostra(`${x.paciente.nome} está em ${x.box}`); void busca(); }} />
{:else if pop?.q === 'muda' && abre}{#key pop}<PopInterna x={abre} {livres} de={pop.de} onfecha={() => (pop = null)} onpronto={() => busca()} />{/key}
{:else if pop?.q === 'box' && abre}{const c = $derived(pop.cuidado)}<PopBox x={abre} cuidado={c} de={pop.de} onfecha={() => (pop = null)} onmudou={() => void busca()} onmuda={(de) => (pop = { q: 'muda', id: abre.id, cuidado: '', de })} />{/if}

<style>
  header .bt {
    margin-left: auto;
  }
  .ronda {
    padding: 14px 26px 16px;
  }
  .trilho {
    position: relative;
    height: 54px;
    border-bottom: 2px solid var(--linha-forte);
  }
  .hora {
    position: absolute;
    top: 0;
    padding-left: 5px;
    border-left: 1px solid var(--linha);
    height: 100%;
    color: var(--tinta-3);
    font-size: 12px;
  }
  .parada {
    position: absolute;
    bottom: -12px;
    width: 26px;
    height: 34px;
    margin-left: -13px;
    transition: left 600ms var(--curva);
  }
  @media (pointer: coarse) {
    .parada {
      width: 44px;
      height: 44px;
      margin-left: -22px;
    }
  }
  .parada i {
    position: absolute;
    bottom: 11px;
    left: calc(50% - 2px);
    width: 4px;
    height: calc(6px + var(--n) * 5px);
    border-radius: 2px;
    background: var(--cor);
    transition: transform 180ms var(--curva);
    transform-origin: bottom;
  }
  .parada:is(:hover, :focus-visible, .vez) i {
    transform: scale(1.6, 1.2);
  }
  .parada.passou i {
    background: var(--atencao);
  }
  .balao {
    position: absolute;
    bottom: calc(100% + 2px);
    left: 0;
    z-index: 5;
    display: none;
    width: max-content;
    max-width: 280px;
    padding: 8px 12px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: var(--papel);
    box-shadow: var(--sombra);
    text-align: left;
    pointer-events: none;
    animation: surge 180ms var(--curva);
  }
  .balao.fim {
    right: 0;
    left: auto;
  }
  .parada:is(:hover, :focus-visible) .balao {
    display: grid;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .mural {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 330px), 1fr));
    gap: 12px;
    align-items: start;
  }
  .box {
    overflow: hidden;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: var(--papel);
    transition: border-color 180ms, box-shadow 180ms;
  }
  .box.vez {
    border-color: var(--cor);
    box-shadow: 0 0 0 3px rgb(249 181 43 / 0.25);
  }
  .box.passou {
    border-color: var(--atencao);
  }
  .quem {
    display: grid;
    width: 100%;
    padding: 12px 16px 10px;
    overflow-wrap: anywhere;
    text-align: left;
  }
  .quem:hover {
    background: var(--nevoa);
  }
  .quem b {
    font-size: 17px;
    font-weight: 600;
    letter-spacing: -0.015em;
  }
  .nb {
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 600;
  }
  .alergia {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 3px 0;
    color: var(--critico);
    font-size: 13px;
    font-weight: 600;
  }
  .oque strong {
    color: var(--critico);
    font-size: 12.5px;
    font-weight: 600;
  }
  .c.cita {
    background: var(--critico-suave);
  }
  .motivo {
    display: -webkit-box;
    overflow: hidden;
    color: var(--tinta);
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }
  .cuidados > .apoio {
    padding: 0 16px 14px;
  }
  .c {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    gap: 10px;
    align-items: center;
    padding: 6px 12px 9px 16px;
    border-top: 1px solid var(--linha);
    background: var(--papel);
    transition: opacity 180ms;
  }
  .c.indo {
    opacity: 0.55;
  }
  .oque {
    display: grid;
    min-height: max(40px, var(--alvo));
    align-content: center;
    text-align: left;
  }
  .oque:hover span {
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-decoration-thickness: 2px;
    text-underline-offset: 3px;
  }
  .t {
    font-weight: 600;
    white-space: nowrap;
  }
  .c .bt {
    min-width: 54px;
    min-height: 38px;
  }
  /* O intervalo enchendo até a hora do cuidado. */
  .nivel {
    position: absolute;
    inset: auto 0 0;
    height: 3px;
    background: var(--linha);
  }
  .nivel i {
    display: block;
    height: 100%;
    background: var(--cor);
    transform-origin: 0;
    transition: transform 900ms var(--curva);
  }
  .c.passou {
    background: var(--atencao-suave);
  }
  .c.passou .t,
  header .passou {
    color: var(--atencao);
  }
  .c.passou .nivel i {
    background: var(--atencao);
  }
  .livre {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 62px;
    padding: 8px 10px 8px 16px;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r-g);
  }
  .livre span {
    display: grid;
  }
  .livre b {
    font-weight: 600;
  }
  .vazia {
    padding: 34px 28px;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r-g);
  }
  @media (pointer: coarse) {
    .c .bt {
      min-width: 64px;
      min-height: 46px;
    }
  }
  @media (max-width: 560px) {
    .ronda {
      padding: 12px 18px 16px;
    }
    .hora:nth-of-type(even) {
      font-size: 0;
    }
  }
</style>
