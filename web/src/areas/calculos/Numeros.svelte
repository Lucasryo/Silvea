<script lang="ts">
  import { tick } from 'svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { deMetros, escreve, leNumero } from '../numero';
  import type { Contas } from './estado.svelte';
  import { OPCOES, origem, paraDigitar, temValor } from './regra';
  import type { Falta, Usou } from './tipos';

  /** Os números que entram, cada um com a origem. Tocar abre ali mesmo; digitar refaz a conta sem botão. */
  const { l, contas, foco = false }: { l: (Usou | Falta)[]; contas: Contas; foco?: boolean } = $props();
  let aberto = $state('');
  let texto = $state('');
  let caixa: HTMLElement;
  /** O campo aberto fica no lugar mesmo que a resposta tire ou mude o número. */
  let segura = $state.raw<Usou | Falta | null>(null);
  const vistos = $derived(segura && !l.some((x) => x.id === segura!.id) ? [...l, segura] : l);
  const noTexto = (x: Usou): boolean => x.id in contas.ditos && !(x.id in contas.trocas);
  const doDono = (x: Usou): boolean => x.de === 'agora' && x.id in contas.trocas;

  async function abre(x: Usou | Falta): Promise<void> {
    aberto = x.id;
    segura = x;
    texto = paraDigitar(x);
    await tick();
    const c = caixa.querySelector<HTMLInputElement>('input');
    c?.focus();
    if (c?.type === 'text') c.select();
  }
  async function fecha(volta: boolean): Promise<void> {
    const id = aberto;
    aberto = '';
    segura = null;
    if (!volta) return;
    await tick();
    caixa.querySelector<HTMLElement>(`[data-n="${id}"]`)?.focus();
  }
  function digita(x: Usou | Falta, t: string): void {
    texto = t;
    if (x.tipo === 'dia') return contas.troca(x.id, t || null);
    const n = leNumero(t);
    // Letra no meio do número não vira conta: fica o aviso, e o resultado some.
    contas.troca(x.id, n !== null && Number.isNaN(n) ? t : n);
  }
  function tecla(e: KeyboardEvent, x: Usou | Falta): void {
    if (e.key === 'Enter') {
      const i = l.findIndex((q) => q.id === x.id), prox = l.slice(i + 1).find((q) => !temValor(q) && q.tipo !== 'sexo' && q.tipo !== 'base');
      void (prox ? abre(prox) : fecha(true));
    } else if (e.key === 'Escape') {
      contas.volta(x.id);
      void fecha(true);
    } else return;
    e.preventDefault();
    e.stopPropagation();
  }
  const primeiroVazio = $derived(foco ? l.find((x) => !temValor(x) && !x.opcional)?.id : undefined);
</script>

<ul class="numeros" bind:this={caixa}>
  {#each vistos as x (x.id)}
    {const tem = $derived(temValor(x) ? x : null)}
    <li class={['n', { falta: !tem, velho: tem?.velho, aberto: aberto === x.id, duplo: x.tipo === 'base' }]}>
      {#if x.tipo === 'sexo' || x.tipo === 'base'}
        <span class="nome">{x.nome}</span>
        <span class="op" role="radiogroup" aria-label={x.nome}>
          {#each OPCOES[x.tipo] as o (o.v)}<button type="button" role="radio" aria-checked={tem?.valor === o.v} onclick={() => contas.troca(x.id, o.v)}>{o.t}</button>{/each}
        </span>
        <small>{tem ? origem(tem, false) : 'Escolha'}</small>
      {:else if aberto === x.id}
        <label class="nome" for="n-{x.id}">{x.nome}</label>
        <span class="v">
          <input id="n-{x.id}" type={x.tipo === 'dia' ? 'date' : 'text'} max={x.tipo === 'dia' ? sessao.hoje : undefined} inputmode={x.casas ? 'decimal' : 'numeric'} autocomplete="off" enterkeyhint="done" aria-invalid={contas.fora[x.id] ? 'true' : undefined} value={texto} oninput={(e) => digita(x, e.currentTarget.value)} onkeydown={(e) => tecla(e, x)} onblur={() => aberto === x.id && void fecha(false)} />
          {#if x.unidade}<i>{x.unidade}</i>{/if}
        </span>
        <small role="alert" class={{ ruim: contas.fora[x.id] }}>{contas.fora[x.id] ?? (deMetros(x.id, texto) === null ? 'Enter guarda, Esc volta' : `São ${escreve(deMetros(x.id, texto))} cm`)}</small>
      {:else}
        <button type="button" class="toca" data-n={x.id} data-foco={primeiroVazio === x.id || undefined} aria-label="{x.nome}: {tem ? `${tem.texto} ${x.unidade ?? ''}` : 'falta'}. Trocar" onclick={() => abre(x)}>
          <span class="nome">{x.nome}</span>
          <span class="v">{#if tem}<b>{tem.texto}</b>{#if x.unidade}<i>{x.unidade}</i>{/if}{:else}<em>{contas.fora[x.id] ? 'Confira' : 'Escrever'}</em>{/if}</span>
          <small>{contas.fora[x.id] ?? (tem ? origem(tem, noTexto(tem)) : temValor(x) || !x.opcional ? 'Falta' : 'Se tiver')}</small>
        </button>
        {#if tem && doDono(tem)}<button type="button" class="volta" onclick={() => contas.volta(x.id)}>Voltar</button>{/if}
      {/if}
    </li>
  {/each}
</ul>
{#each vistos as x (x.id)}{#if !temValor(x) && x.porque}<p class="porque">{x.porque}</p>{/if}{/each}

<style>
  .numeros {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(128px, 1fr));
    gap: 8px;
  }
  .n {
    position: relative;
    display: grid;
    align-content: center;
    gap: 1px;
    min-width: 0;
    min-height: 66px;
    padding: 7px 11px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: var(--papel);
    transition: border-color 160ms, background-color 160ms;
  }
  .n:hover {
    border-color: var(--linha-forte);
  }
  .falta {
    border-style: dashed;
    border-color: var(--linha-forte);
  }
  .aberto {
    border-style: solid;
    border-color: var(--tinta);
    box-shadow: 0 0 0 3px rgb(249 181 43 / 0.35);
  }
  .toca {
    display: grid;
    gap: 1px;
    width: 100%;
    margin: -7px -11px;
    padding: 7px 11px;
    box-sizing: content-box;
    text-align: left;
  }
  .nome,
  small {
    color: var(--tinta-3);
    font-size: 12px;
  }
  .v {
    display: flex;
    align-items: baseline;
    gap: 4px;
    min-width: 0;
  }
  b {
    font-size: 16px;
    font-weight: 600;
  }
  i {
    color: var(--tinta-2);
    font-size: 12.5px;
    font-style: normal;
  }
  em {
    font-style: normal;
    font-weight: 550;
  }
  .velho small,
  .ruim {
    color: var(--atencao);
  }
  input {
    width: 100%;
    min-width: 0;
    padding: 0;
    border: 0;
    outline: none;
    background: none;
    font-size: max(16px, var(--campo));
    font-weight: 600;
  }
  .volta {
    position: absolute;
    right: 0;
    top: 0;
    min-height: 28px;
    padding: 4px 9px;
    color: var(--tinta-2);
    font-size: 12px;
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-underline-offset: 3px;
  }
  .op {
    display: flex;
    gap: 3px;
    margin: 1px -5px;
  }
  .op button {
    min-height: var(--alvo);
    padding: 2px 7px;
    border-radius: 6px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .op [aria-checked='true'] {
    background: var(--suave);
    color: var(--tinta);
    font-weight: 600;
    box-shadow: inset 0 0 0 1px var(--cor);
  }
  .duplo {
    grid-column: 1 / -1;
  }
  @media (min-width: 700px) {
    .duplo {
      grid-column: span 2;
    }
  }
  .porque {
    margin-top: 8px;
    color: var(--atencao);
    font-size: 13px;
  }
  @media (pointer: coarse) {
    .volta {
      min-height: 44px;
    }
  }
</style>
