<script lang="ts">
  import { tick } from 'svelte';
  import { recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { plural } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import Icone from '../pecas/Icone.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { cria, muda, type Roteiro } from './dados';
  interface Props { r: Roteiro | null; de: Origem; onmudou: () => void; onfecha: () => void }
  const { r, de, onmudou, onfecha }: Props = $props();
  // svelte-ignore state_referenced_locally
  let nome = $state(r?.nome ?? '');
  // svelte-ignore state_referenced_locally
  let cada = $state<number | null>(r?.cada_dias ?? null);
  let k = 0;
  // svelte-ignore state_referenced_locally
  let itens = $state<{ k: number; id?: string; texto: string }[]>(r ? r.itens.map((i) => ({ k: k++, id: i.id, texto: i.texto })) : [{ k: k++, texto: '' }]);
  let ul: HTMLElement;
  let indo = $state(false);
  let erro = $state('');
  const CADA = [[null, 'Quando precisar'], [1, 'Todo dia'], [7, 'Toda semana'], [30, 'Todo mês'], [180, 'Seis meses']] as const;
  const certos = $derived(itens.filter((i) => i.texto.trim().length > 2));
  async function poe(depois: number): Promise<void> {
    itens.splice(depois + 1, 0, { k: k++, texto: '' });
    await tick();
    ul.querySelectorAll('input')[depois + 1]?.focus();
  }
  async function guarda(fecha: () => void, ativo?: boolean): Promise<void> {
    indo = true;
    erro = '';
    const corpo = { nome: nome.trim(), cada_dias: cada, itens: certos.map(({ id, texto }) => ({ id, texto: texto.trim() })) };
    try {
      await (r ? muda(`/listas/${r.id}`, ativo === undefined ? { versao: r.versao, ...corpo } : { versao: r.versao, ativo }) : cria('/listas', corpo));
      onmudou();
      fecha();
      avisos.mostra(ativo === false ? 'Roteiro fora de uso. O que já foi respondido fica.' : 'Roteiro guardado.');
    } catch (e) {
      erro = recado(e);
    } finally {
      indo = false;
    }
  }
  const falta = $derived(nome.trim().length < 2 ? 'Falta o nome.' : !certos.length ? 'Escreva ao menos um item.' : '');
</script>

<Pop capa="tarefa" titulo={r ? r.nome : 'Roteiro novo'} sub="Escreva cada item como pergunta de sim ou não." tipo="gaveta" largura={480} {de} {onfecha}>
  <div class="pilha">
    <label class="campo"><span>Nome</span><input class="entrada" maxlength="80" placeholder="Abertura da sala de procedimento" bind:value={nome} /></label>
    <div class="campo"><span>De quanto em quanto tempo</span><div class="linha quebra" role="radiogroup" aria-label="De quanto em quanto tempo">{#each CADA as [n, t] (t)}<button class="pilula" role="radio" aria-checked={cada === n} onclick={() => (cada = n)}>{t}</button>{/each}{#if cada && !CADA.some(([n]) => n === cada)}<button class="pilula" role="radio" aria-checked="true">{plural(cada, 'dia', 'dias')}</button>{/if}</div></div>
    <div class="campo"><span>Itens</span>
      <ul bind:this={ul}>{#each itens as i, n (i.k)}<li class="linha"><span class="n">{n + 1}</span><input class="entrada" maxlength="300" aria-label="Item {n + 1}" placeholder="A lixeira foi trocada?" bind:value={i.texto} onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); void poe(n); } }} />{#if itens.length > 1}<button class="bt solto so" aria-label="Tirar o item {n + 1}" onclick={() => itens.splice(n, 1)}><Icone nome="x" /></button>{/if}</li>{/each}</ul>
      <button class="bt mais" disabled={itens.length > 59} onclick={() => poe(itens.length - 1)}>Mais um item</button>
    </div>
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    {#if falta && !erro}<p class="miudo" role="status">{falta}</p>{/if}
  </div>
  {#snippet pe(fecha)}{#if r}<button class="bt solto" disabled={indo} onclick={() => guarda(fecha, !r.ativo)}>{r.ativo ? 'Tirar de uso' : 'Voltar a usar'}</button><span class="cresce"></span>{/if}<button class="bt tinta" disabled={indo || nome.trim().length < 2 || !certos.length} onclick={() => guarda(fecha)}>Guardar</button>{/snippet}
</Pop>

<style>
  li {
    gap: 6px;
    margin-bottom: 6px;
  }
  .n {
    width: 18px;
    color: var(--tinta-3);
    font-size: 13px;
  }
  .mais {
    justify-self: start;
    margin-left: 24px;
  }
</style>
