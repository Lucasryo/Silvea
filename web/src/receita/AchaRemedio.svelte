<script lang="ts">
  import { le, recado } from '../nucleo/api';
  import { lista } from '../nucleo/texto';
  import type { Medicamento } from '../nucleo/tipos';
  import { andou } from '../pecas/lugar';
  import Icone from '../pecas/Icone.svelte';
  import { injetaveisAntes } from './injetavel';
  import type { Escolha } from './unidade';

  /** Busca no catálogo. Fora dele também vale: entra como a pessoa escreveu. */
  interface Props { onescolhe: (m: Escolha) => void; ja?: string[]; foco?: boolean; solta?: boolean; /** Na sala de infusão o injetável vem primeiro. */ injetavel?: boolean }
  const { onescolhe, ja = [], foco = false, solta = false, injetavel = false }: Props = $props();
  const id = $props.id();
  let texto = $state('');
  let itens = $state.raw<Medicamento[]>([]);
  let buscou = $state('');
  let sobram = $state(0);
  /** Buscou pela marca: o que ela leva. */
  let marca = $state.raw<{ nome: string; substancias: string[] } | null>(null);
  let vez = $state(0);
  let aberto = $state(false);
  let erro = $state('');
  let t: ReturnType<typeof setTimeout> | undefined;
  let corta: AbortController | undefined;
  let campo: HTMLInputElement;
  const TIPO = { simples: '', antibiotico: 'antibiótico', controlado: 'controlado' };
  export function foca(): void {
    campo.focus();
  }
  function digita(): void {
    clearTimeout(t);
    corta?.abort();
    erro = '';
    const b = texto.trim();
    if (b.length < 2) {
      aberto = false;
      return;
    }
    t = setTimeout(() => {
      const c = (corta = new AbortController());
      le<{ itens: Medicamento[]; marca?: typeof marca }>(`/medicamentos?busca=${encodeURIComponent(b)}`, { sinal: c.signal }).then(
        (r) => {
          const l = injetavel ? injetaveisAntes(r.itens) : r.itens;
          itens = l.slice(0, 7);
          sobram = l.length - itens.length;
          marca = r.marca ?? null;
          buscou = b;
          vez = 0;
          aberto = true;
        },
        (e) => c.signal.aborted || (erro = recado(e)),
      );
    }, 200);
  }
  /** `Pomada X 20 g` do jeito que veio. A unidade sai do nome quando dá. */
  function livre(nome: string): Escolha {
    const u = /xarope|solu|suspens/i.test(nome) ? 'ml' : /gota/i.test(nome) ? 'gota' : /c[áa]psula/i.test(nome) ? 'cápsula' : /pomada|creme|gel/i.test(nome) ? 'aplicação' : 'comprimido';
    return { id: null, nome: nome[0]!.toUpperCase() + nome.slice(1), unidade: u };
  }
  function escolhe(i: number): void {
    const m = itens[i] ?? livre(buscou);
    texto = '';
    aberto = false;
    onescolhe(m);
  }
  function tecla(e: KeyboardEvent): void {
    if (!aberto) return;
    const n = itens.length + 1;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      vez = (vez + (e.key === 'ArrowDown' ? 1 : -1) + n) % n;
    } else if (e.key === 'Enter') {
      e.preventDefault();
      escolhe(vez);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      aberto = false;
    }
  }
</script>

<div class={['acha', { solta }]}>
  <Icone nome="busca" />
  <input bind:this={campo} class="entrada" type="text" autocomplete="off" spellcheck="false" placeholder="Buscar medicamento" aria-label="Buscar medicamento" bind:value={texto} oninput={digita} onkeydown={tecla} onblur={() => setTimeout(() => (aberto = false), 150)} role="combobox" aria-expanded={aberto} aria-controls="{id}l" aria-activedescendant={aberto ? `${id}${vez}` : undefined} data-foco={foco || undefined} />
  <ul id="{id}l" role="listbox" aria-label="Medicamentos" hidden={!aberto}>
    {#if marca}<li class="resto" role="option" aria-selected="false" aria-disabled="true"><small>{marca.nome} leva {lista(marca.substancias)}.{itens.length ? '' : ' O catálogo não tem um remédio com tudo isso: escreva à mão, como está na caixa.'}</small></li>{/if}
    {#each itens as m, i (m.id)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <li id="{id}{i}" role="option" aria-selected={i === vez} onclick={() => escolhe(i)} onpointermove={(e) => andou(e) && (vez = i)}><b>{m.nome}</b><small>{[m.unidade, TIPO[m.tipo], ja.includes(m.id) ? 'já na receita' : ''].filter(Boolean).join(', ')}</small></li>
    {/each}
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <li id="{id}{itens.length}" role="option" aria-selected={vez === itens.length} onclick={() => escolhe(itens.length)} onpointermove={(e) => andou(e) && (vez = itens.length)}><b>Usar "{buscou}"</b><small>{marca && !itens.length ? 'escrito à mão, com o nome da marca' : 'fora do catálogo, os avisos podem não reconhecer'}</small></li>
    {#if sobram}<li class="resto" role="option" aria-selected="false" aria-disabled="true"><small>{sobram === 1 ? 'Há mais um.' : `Há mais ${sobram}.`} Escreva mais do nome para ver.</small></li>{/if}
  </ul>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
</div>

<style>
  .acha {
    position: relative;
    flex: 1;
    min-width: 0;
  }
  .acha > :global(svg) {
    position: absolute;
    left: 16px;
    top: 16px;
    color: var(--tinta-2);
  }
  .entrada {
    min-height: 44px;
    padding-left: 48px;
  }
  ul {
    position: absolute;
    z-index: 6;
    left: 0;
    right: 0;
    margin-top: 6px;
    padding: 6px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--papel);
    box-shadow: var(--sombra);
    animation: sobe 200ms var(--curva);
  }
  .solta ul {
    position: static;
    box-shadow: none;
  }
  .resto {
    cursor: default;
  }
  li {
    display: grid;
    align-content: center;
    min-height: 44px;
    padding: 5px 12px;
    border-radius: var(--r);
    cursor: pointer;
  }
  li[aria-selected='true'] {
    background: var(--suave);
  }
  b {
    font-weight: 600;
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
</style>
