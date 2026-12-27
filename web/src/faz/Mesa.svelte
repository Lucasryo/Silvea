<script lang="ts">
  import { untrack } from 'svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import Gota from '../pecas/Gota.svelte';
  import Icone from '../pecas/Icone.svelte';
  import type { Caso } from './caso.svelte';
  import type { Passo } from './entende';
  import { simples } from './vazias';
  import { pedindo } from './estado.svelte';
  import Gotas from './Gotas.svelte';
  import { contexto, quemAberto, type Aberto } from './mundo';
  import { caso, segue } from './regras';

  /**
   * O pedido na mesa. A frase fica acesa no alto, e cada campo é uma gota que diz de onde veio: olhar a gota acende
   * o pedaço da frase. Um passo por vez; o que se desfaz acontece aqui, o que se assina ou se paga abre preenchido.
   */
  interface Props { texto: string; ontem: (n: number) => void; onsai: () => void; onvolta: () => void }
  const { texto, ontem, onsai, onvolta }: Props = $props();
  let casos = $state.raw<Caso[]>(pedindo.volta ?? []);
  let lida = $state('');
  // svelte-ignore state_referenced_locally
  let visto = $state(pedindo.volta ? texto : '');
  let vez = $state(0);
  let edita = $state('');
  let gotas = $state<ReturnType<typeof Gotas>>();
  let botao = $state<HTMLButtonElement>();
  pedindo.volta = null;
  // O leitor desce enquanto a pessoa ainda escreve.
  const leitor = import('./leitor').catch(() => null);
  let aberto: Promise<Aberto | null> | undefined;
  const c = $derived(casos[vez]);
  $effect(() => ontem(casos.length));

  $effect(() => {
    const t = texto;
    if (!t.trim()) return void untrack(() => lida && ((casos = []), (lida = '')));
    // Espera a pessoa parar: "marca a Nair" não pode virar pedido no meio do nome.
    let vale = true;
    const id = setTimeout(async () => {
      const r = await (await leitor)?.lePedido(t, contexto());
      if (!vale || !r) return;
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
    edita = '';
    for (const x of novos) if (x.vendo && !x.campos.length) void x.olha();
  }

  /** O Enter da busca. Falta algo: leva o cursor até lá. Está pronto: faz. */
  export function enter(): void {
    // Enter no meio da frase não vale para o que ela dizia antes.
    if (!c || c.vendo || c.indo || visto !== texto) return;
    if (gotas?.temAberto()) return gotas.foca();
    if (c.pronto) void vai();
  }
  async function vai(levar?: boolean): Promise<void> {
    const x = c;
    if (!x) return;
    const r = await segue(x, levar);
    if (!r) return;
    const eu = sessao.eu!.usuario.id;
    void import('./moldes').then((q) => q.lembra(eu, q.molde(x.p, x.m)), () => {});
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
    edita = '';
    requestAnimationFrame(() => (c?.falta ? gotas?.foca() : botao?.focus()));
  }

  const depois = $derived(casos.filter((x) => x !== c));
</script>

{#if c}
  {#key c.k}
    <section class="mesa surge" aria-label="O que entendi: {c.r.titulo(c)}">
      <header><Gota t={17} /><h3>{c.r.titulo(c)}</h3>{#if casos.length > 1}<span class="miudo">{vez + 1} de {casos.length}</span>{/if}</header>
      <Gotas bind:this={gotas} {c} bind:edita onrespondeu={() => c?.falta || botao?.focus()} />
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
