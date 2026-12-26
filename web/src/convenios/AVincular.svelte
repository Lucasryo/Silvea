<script lang="ts">
  import { SvelteMap } from 'svelte/reactivity';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import { opcoes } from './opcoes.svelte';
  import type { AVincular } from './tipos';

  /**
   * O que estava só escrito nas fichas, de um lado, e o convênio da lista, do outro. Escolher puxa o fio entre os dois,
   * e ligar leva todas as fichas daquele nome de uma vez. A palavra fica aprendida.
   */
  interface Props { itens: AVincular[]; fichas: number; onmudou: () => void }
  const { itens, fichas, onmudou }: Props = $props();
  const PARTICULAR = 'particular', NOVO = 'novo';
  const escolha = new SvelteMap<string, string>();
  const feitos = new SvelteMap<string, string>();
  let indo = $state('');
  let erro = $state('');
  let todos = $state(false);
  void opcoes.busca();
  const vale = (x: AVincular): string => escolha.get(x.texto) ?? x.sugestao?.id ?? '';
  const vivos = $derived(itens.filter((x) => !feitos.has(x.texto)));
  const prontos = $derived(vivos.filter((x) => x.sugestao && !escolha.has(x.texto)));
  const vistos = $derived(todos ? itens : itens.slice(0, 5));
  const lista = (x: AVincular): { id: Id; nome: string }[] => opcoes.itens ?? (x.sugestao ? [x.sugestao] : []);
  async function liga(x: AVincular): Promise<number | null> {
    let id: Id | null = vale(x) === PARTICULAR ? null : vale(x);
    let nome = id === null ? 'Particular' : (opcoes.itens?.find((o) => o.id === id)?.nome ?? '');
    indo = x.texto;
    erro = '';
    try {
      if (id === NOVO) {
        const o = await opcoes.cria(x.texto);
        id = o.id;
        nome = o.nome;
        escolha.set(x.texto, o.id);
      }
      // O servidor leva até 2000 por vez e diz quantas faltam.
      let quantas = 0;
      for (let faltam = 1; faltam > 0; ) {
        const r = await pede<{ quantas: number; faltam: number }>('POST', '/convenios/vincular', { texto: x.texto, convenio_id: id });
        quantas += r.quantas;
        faltam = r.quantas ? r.faltam : 0;
      }
      feitos.set(x.texto, nome);
      return quantas;
    } catch (e) {
      erro = recado(e);
      return null;
    } finally {
      indo = '';
    }
  }
  const volta = (): void => void setTimeout(() => { onmudou(); feitos.clear(); }, 900);
  async function uma(x: AVincular): Promise<void> {
    const n = await liga(x);
    if (n === null) return;
    avisos.mostra(`${plural(n, 'ficha ligada', 'fichas ligadas')} a ${feitos.get(x.texto)}`);
    volta();
  }
  async function sugeridas(): Promise<void> {
    let n = 0;
    for (const x of prontos) {
      const q = await liga(x);
      if (q === null) break;
      n += q;
    }
    if (n) avisos.mostra(`${plural(n, 'ficha ligada', 'fichas ligadas')} ao convênio certo`);
    volta();
  }
</script>

<section class="solto sobe" aria-label="Convênios a vincular">
  <header>
    <h2>{plural(fichas, 'ficha tem', 'fichas têm')} o convênio só escrito</h2>
    <p class="apoio cresce">Ligue cada nome à lista: o preço, o prazo e o extrato passam a valer para todas.</p>
    {#if prontos.length > 1}<button class="bt" disabled={Boolean(indo)} onclick={sugeridas}>Ligar {prontos.length} de uma vez</button>{/if}
  </header>
  <ul>
    {#each vistos as x (x.texto)}
      {const v = $derived(vale(x))}{const pronto = $derived(feitos.has(x.texto))}
      <li class={{ pronto, puxado: v, certo: escolha.has(x.texto) }}>
        <span class="era"><b class="corta">{x.texto}</b><small>{plural(x.fichas, 'ficha', 'fichas')}</small></span>
        <i class="fio" aria-hidden="true"></i>
        <span class="vira">
          <select class="entrada" aria-label="{x.texto} é qual convênio?" value={v} disabled={pronto || indo === x.texto} onchange={(e) => escolha.set(x.texto, e.currentTarget.value)}>
            <option value="" disabled>Escolha</option>
            {#each lista(x) as o (o.id)}<option value={o.id}>{o.nome}</option>{/each}
            <option value={PARTICULAR}>Particular</option>
            {#if !x.sugestao}<option value={NOVO}>Cadastrar "{x.texto}"</option>{/if}
          </select>
          <button class="bt" disabled={!v || pronto || Boolean(indo)} aria-label="Ligar {x.texto}" onclick={() => uma(x)}>{pronto ? 'Ligado' : 'Ligar'}</button>
        </span>
      </li>
    {/each}
  </ul>
  {#if itens.length > 5 && !todos}<button class="bt solto mais" onclick={() => (todos = true)}>Ver os outros {itens.length - 5}</button>{/if}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
</section>

<style>
  .solto {
    display: grid;
    gap: 6px;
    padding: 16px 20px 10px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 16px;
  }
  header p {
    flex-basis: 260px;
  }
  li {
    display: grid;
    grid-template-columns: minmax(0, 200px) minmax(32px, 140px) minmax(0, 360px);
    align-items: center;
    gap: 14px;
    padding: 9px 0;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  .era {
    min-width: 0;
  }
  .era b {
    display: block;
    font-weight: 600;
  }
  .era small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .vira {
    display: flex;
    gap: 8px;
    min-width: 0;
  }
  .vira select {
    flex: 1;
    min-width: 0;
    height: var(--alvo);
    min-height: 0;
    padding-block: 0;
  }
  .vira .bt {
    flex: none;
  }
  /* O fio: pontilhado enquanto é só um nome, inteiro quando se sabe a quem pertence. A gota corre por ele ao ligar. */
  .fio {
    position: relative;
    height: 2px;
    background: repeating-linear-gradient(90deg, var(--linha-forte) 0 4px, transparent 4px 9px);
  }
  .fio::before,
  .fio::after {
    position: absolute;
    top: 0;
    left: 0;
    height: 2px;
    content: '';
  }
  .fio::before {
    width: 100%;
    background: var(--cor);
    transform: scaleX(0);
    transform-origin: 0 50%;
    transition: transform 420ms var(--curva);
  }
  /* Sugerido vai até o meio: falta alguém dizer que sim. */
  .puxado .fio::before {
    transform: scaleX(0.5);
  }
  .certo .fio::before,
  .pronto .fio::before {
    transform: none;
  }
  @media (hover: hover) and (pointer: fine) {
    li:not(.certo, .pronto, :hover, :focus-within) .vira .bt {
      opacity: 0;
    }
  }
  .fio::after {
    top: -4px;
    width: 10px;
    height: 10px;
    border-radius: 50% 50% 50% 0;
    background: var(--cor);
    opacity: 0;
    rotate: -135deg;
  }
  .pronto .fio::after {
    left: calc(100% - 10px);
    opacity: 1;
    transition: left 560ms var(--curva), opacity 120ms;
  }
  .mais {
    justify-self: start;
    margin-left: -12px;
  }
  @media (max-width: 760px) {
    .solto {
      padding: 14px 14px 8px;
    }
    li {
      grid-template-columns: minmax(0, auto) minmax(24px, 1fr);
      gap: 8px 12px;
      padding: 12px 0;
    }
    .vira {
      grid-column: 1 / -1;
    }
    header .bt {
      width: 100%;
    }
  }
</style>
