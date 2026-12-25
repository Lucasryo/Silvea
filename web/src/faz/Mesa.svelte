<script lang="ts">
  import { untrack } from 'svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import Gota from '../pecas/Gota.svelte';
  import Icone from '../pecas/Icone.svelte';
  import type { Campo, Caso } from './caso.svelte';
  import { simples, type Passo } from './entende';
  import { pedindo } from './estado.svelte';
  import { plano } from './frase';
  import { lePedido } from './leitor';
  import { lembra, molde } from './moldes';
  import { contexto, quemAberto, type Aberto } from './mundo';
  import { caso, segue } from './regras';

  /**
   * O pedido na mesa. A frase fica acesa no alto, e cada campo é uma gota que diz de onde veio: olhar a gota acende
   * o pedaço da frase. Um passo por vez; o que se desfaz acontece aqui, o que se assina ou se paga abre preenchido.
   */
  interface Props { texto: string; ontem: (n: number) => void; onsai: () => void; onvolta: () => void }
  const { texto, ontem, onsai, onvolta }: Props = $props();
  /** Vem junto, em arquivo à parte: quem só aperta Enter não espera por ele. */
  const editor = import('./Editor.svelte');
  let casos = $state.raw<Caso[]>(pedindo.volta ?? []);
  let lida = $state('');
  // svelte-ignore state_referenced_locally
  let visto = $state(pedindo.volta ? texto : '');
  let vez = $state(0);
  let edita = $state('');
  let olha = $state('');
  let caixa = $state<HTMLElement>();
  let botao = $state<HTMLButtonElement>();
  pedindo.volta = null;
  let aberto: Promise<Aberto | null> | undefined;
  const c = $derived(casos[vez]);
  /** O que está aberto para mexer: o que a pessoa tocou, o que falta, ou a hora que não está livre. */
  const campo = $derived(c && (c.acha(edita) ?? c.falta ?? c.campos.find((x) => x.confere && x.jeito === 'quando' && x.opcoes?.length)));
  $effect(() => ontem(casos.length));

  $effect(() => {
    const t = texto;
    if (!t.trim()) return void untrack(() => lida && ((casos = []), (lida = '')));
    // Espera a pessoa parar: "marca a Nair" não pode virar pedido no meio do nome.
    let vale = true;
    const id = setTimeout(async () => {
      const r = await lePedido(t, contexto());
      if (!vale) return;
      const v = simples(r.passos) ? [] : r.passos;
      lida = r.lida;
      visto = t;
      void monta(v);
    }, 240);
    return () => {
      vale = false;
      clearTimeout(id);
    };
  });
  /** Quem não mudou com a nova letra fica como está, com o que a pessoa já acertou à mão. */
  async function monta(v: Passo[]): Promise<void> {
    const antes = new Map(casos.map((x) => [JSON.stringify(x.p), x]));
    const falta = v.some((p) => !antes.has(JSON.stringify(p)));
    const m = falta ? { ...contexto(), aberto: await (aberto ??= quemAberto()) } : null;
    const novos = v.map((p) => antes.get(JSON.stringify(p)) ?? caso(p, m!));
    if (novos.length === casos.length && novos.every((x, i) => x === casos[i])) return;
    casos = novos;
    vez = 0;
    edita = olha = '';
    for (const x of novos) if (x.vendo && !x.campos.length) void x.olha();
  }

  /** O Enter da busca. Falta algo: leva o cursor até lá. Está pronto: faz. */
  export function enter(): void {
    // Enter no meio da frase não vale para o que ela dizia antes.
    if (!c || c.vendo || c.indo || visto !== texto) return;
    if (campo) return foca();
    if (c.pronto) void vai();
  }
  function foca(): void {
    const x = caixa?.querySelector<HTMLElement>('.editor [aria-pressed="true"], .editor [data-primeiro], .editor input, .editor textarea, .editor button');
    x?.focus();
    if (x instanceof HTMLInputElement && x.type === 'text') x.select();
  }
  function abre(x: Campo): void {
    edita = edita === x.k ? '' : x.k;
    if (edita) requestAnimationFrame(foca);
  }
  /** Respondeu uma: vai à próxima que falta, ou ao botão. */
  function respondeu(): void {
    edita = '';
    requestAnimationFrame(() => (c?.falta ? foca() : botao?.focus()));
  }
  async function vai(levar?: boolean): Promise<void> {
    const x = c;
    if (!x) return;
    const r = await segue(x, levar);
    if (!r) return;
    lembra(sessao.eu!.usuario.id, molde(x.p, x.m));
    acabou(x, r === 'levado');
  }
  async function outra(): Promise<void> {
    const x = c, s = c?.saida;
    if (!x || !s) return;
    x.indo = true;
    const ok = await s.faz().catch(() => false);
    x.indo = false;
    if (ok) acabou(x, false);
  }
  function acabou(x: Caso, saiu: boolean): void {
    const resto = casos.filter((y) => y !== x);
    if (saiu || !resto.length) {
      pedindo.resto = resto;
      onsai();
      return;
    }
    casos = resto;
    vez = 0;
    edita = olha = '';
    requestAnimationFrame(() => (c?.falta ? foca() : botao?.focus()));
  }

  /** A frase em pedaços: o que virou campo fica em tinta, o que ninguém usou fica riscado, o resto é conversa. */
  const frase = $derived.by(() => {
    if (!c) return [];
    const t = c.p.frase, s = plano(t);
    const marca = new Array<string>(t.length).fill('');
    const poe = (trecho: string | undefined, k: string): void => {
      for (const w of (trecho ?? '').split(' ').length > 6 ? [trecho!] : [trecho ?? '']) {
        const i = w ? s.indexOf(plano(w)) : -1;
        if (i >= 0) for (let j = i; j < i + w.length; j++) marca[j] ||= k;
        else for (const y of w.split(' ')) {
          const n = y.length > 1 ? s.indexOf(plano(y)) : -1;
          if (n >= 0) for (let j = n; j < n + y.length; j++) marca[j] ||= k;
        }
      }
    };
    for (const x of c.campos) poe(x.trecho, x.k);
    poe(c.p.sobrou, '-');
    const v: { t: string; k: string }[] = [];
    [...t].forEach((ch, i) => (v.at(-1)?.k === marca[i] ? (v.at(-1)!.t += ch) : v.push({ t: ch, k: marca[i] ?? '' })));
    return v;
  });
  const depois = $derived(casos.filter((x) => x !== c));
</script>

{#if c}
  {#key c.k}
    <section class="mesa surge" bind:this={caixa} aria-label="O que entendi: {c.r.titulo(c)}">
      <header><Gota t={17} /><h3>{c.r.titulo(c)}</h3>{#if casos.length > 1}<span class="miudo">{vez + 1} de {casos.length}</span>{/if}</header>
      <p class="frase" aria-label="Da sua frase">{#each frase as f, i (i)}{#if f.k === '-'}<s title="Não usei esta parte">{f.t}</s>{:else if f.k}<mark class={{ acesa: olha === f.k || edita === f.k }}>{f.t}</mark>{:else}{f.t}{/if}{/each}</p>
      {#if c.p.sobrou}<p class="miudo">Não usei: {c.p.sobrou}.</p>{/if}
      <div class="gotas" role="group" aria-label="Campos">
        {#each c.campos as x, i (x.k)}
          <button class={['sobe', { falta: x.v === null, confere: x.confere, sim: campo?.k === x.k }]} style:--i={i} aria-expanded={campo?.k === x.k}
            onpointerenter={() => (olha = x.k)} onpointerleave={() => (olha = '')} onfocus={() => (olha = x.k)} onblur={() => (olha = '')} onclick={() => abre(x)}>
            <small>{x.nome}</small><b>{x.v === null ? (x.pede ?? 'Falta') : x.t}</b><i>{x.confere ?? (x.v === null ? 'falta' : x.de)}</i>
          </button>
        {/each}
        {#if c.vendo && !c.campos.length}<span class="vendo" role="status">Vendo</span>{/if}
      </div>
      {#if campo && !c.vendo}{#key `${campo.k}${campo.v === null}`}{#await editor then { default: Editor }}<Editor caso={c} {campo} onpronto={respondeu} />{/await}{/key}{/if}
      {#if c.nao}<p class="nao" role="status">{c.nao}</p>{/if}
      {#if c.erro}<p class="erro" role="alert">{c.erro}</p>{/if}
      <footer>
        {#if c.saida}<button class="bt tinta" disabled={c.indo} onclick={outra}>{c.saida.t}</button>
        {:else}<button class="bt tinta" bind:this={botao} disabled={!c.pronto || c.indo} onclick={() => vai()}>{c.r.botao(c)}</button>{/if}
        {#if c.r.aqui && c.r.leva}<button class="bt" disabled={c.vendo || c.indo || Boolean(c.nao)} onclick={() => vai(true)}>Ver na agenda antes</button>{/if}
        <span class="miudo cresce">{c.r.diz(c)}</span>
      </footer>
    </section>
  {/key}
  {#if depois.length}
    <div class="fila" role="group" aria-label="{plural(depois.length, 'outro pedido', 'outros pedidos')} da mesma frase">
      {#each depois as x (x.k)}<button onclick={() => { vez = casos.indexOf(x); edita = ''; }}><b>{x.r.titulo(x)}</b><span class="miudo corta">{x.campos.filter((y) => y.v !== null).map((y) => y.t).join(', ')}</span>{#if x.falta}<span class="miudo falta-n">falta {x.falta.nome.toLowerCase()}</span>{/if}</button>{/each}
      <button class="so" aria-label="Fechar os pedidos" onclick={() => { casos = []; onvolta(); }}><Icone nome="x" /></button>
    </div>
  {/if}
{/if}

<style>
  /* Do tamanho da lista: a caixa da frase não sai do lugar enquanto se escreve. */
  .mesa {
    display: grid;
    align-content: start;
    min-height: min(396px, 48dvh);
    gap: 12px;
    padding: 14px 0 16px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  h3 {
    flex: 1;
    font-size: 16px;
    font-weight: 650;
  }
  .frase {
    color: var(--tinta-3);
    line-height: 1.7;
    overflow-wrap: anywhere;
  }
  mark {
    padding: 1px 0;
    background: linear-gradient(var(--cor), var(--cor)) 0 100% / 100% 1.5px no-repeat;
    color: var(--tinta);
    transition: background-size 0.22s var(--curva);
  }
  mark.acesa {
    border-radius: 3px;
    background-size: 100% 100%;
    color: var(--sobre-cor);
  }
  s {
    color: var(--tinta-3);
    text-decoration-thickness: 1px;
  }
  .gotas {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  /* Uma gota deitada: o canto de cima é a ponta dela. */
  .gotas button {
    display: grid;
    gap: 1px;
    max-width: 100%;
    min-height: 58px;
    padding: 7px 14px 8px;
    border: 1px solid var(--linha-forte);
    border-radius: 3px 16px 16px;
    background: var(--papel);
    text-align: left;
    transition: border-color 0.18s var(--curva), transform 0.18s var(--curva), box-shadow 0.18s var(--curva);
  }
  .gotas button:hover {
    transform: translateY(-1px);
    box-shadow: var(--sombra);
  }
  .gotas small,
  .gotas i {
    color: var(--tinta-2);
    font-size: 12px;
    font-style: normal;
  }
  .gotas b {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .gotas .sim {
    border-color: var(--cor-funda);
    box-shadow: 0 0 0 1px var(--cor-funda);
  }
  .gotas .falta {
    border-style: dashed;
    border-color: var(--cor-funda);
    background: var(--suave);
  }
  .gotas .confere i {
    color: var(--atencao);
  }
  .vendo {
    min-height: 58px;
    padding: 18px 2px;
    color: var(--tinta-3);
  }
  .nao {
    padding: 10px 12px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 10px;
  }
  footer .miudo {
    flex: 1 1 200px;
  }
  .fila {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 0 -18px;
    padding: 10px 18px 14px;
    border-top: 1px solid var(--linha);
  }
  .fila button:not(.so) {
    display: flex;
    flex: 1 1 200px;
    align-items: center;
    gap: 8px;
    min-width: 0;
    min-height: var(--alvo);
    padding: 4px 12px;
    border-radius: var(--r);
    background: var(--bandeja);
    text-align: left;
  }
  .fila b {
    flex: none;
    font-weight: 600;
  }
  .fila .so {
    display: grid;
    place-items: center;
    width: var(--alvo);
    height: var(--alvo);
    border-radius: var(--r);
  }
  .falta-n {
    flex: none;
    color: var(--atencao);
  }
</style>
