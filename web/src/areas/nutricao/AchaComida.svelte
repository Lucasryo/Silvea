<script lang="ts">
  import { recado } from '../../nucleo/api';
  import { semAcento } from '../../nucleo/texto';
  import type { Origem } from '../../pecas/lugar';
  import { procura } from './mesa.svelte';
  import { emGramas, medidaNo } from './regra';
  import type { Alimento } from './tipos';

  /** Três letras, seta e Enter. A linha já mostra o que uma medida leva, nas mesmas colunas da mesa. */
  interface Props { nome: string; marca: string; dica?: string; semReceita?: boolean; onescolhe: (a: Alimento) => void; onnovo?: ((q: 'receita' | 'alimento', texto: string, de: Origem) => void) | undefined; onsobe?: () => void }
  const { nome, marca, dica = 'Pôr alimento', semReceita = false, onescolhe, onnovo, onsobe }: Props = $props();
  const id = $props.id();
  let texto = $state('');
  let l = $state.raw<Alimento[] | null>(null);
  let vez = $state(0);
  let erro = $state('');
  let campo: HTMLInputElement;
  let caixa = $state<HTMLElement>();
  let n = 0;
  let t: ReturnType<typeof setTimeout>;
  function busca(q: string): void {
    const v = ++n;
    procura(q).then((r) => {
      if (v !== n) return;
      l = (semReceita ? r.filter((a) => !a.receita) : r).slice(0, 8);
      vez = 0;
      erro = '';
      requestAnimationFrame(() => caixa?.scrollIntoView({ block: 'nearest' }));
    }, (e: unknown) => v === n && (erro = recado(e)));
  }
  function digita(): void {
    clearTimeout(t);
    if (texto.trim().length < 2) {
      n++;
      l = null;
      return;
    }
    t = setTimeout(() => busca(texto), 70);
  }
  const extras = $derived(onnovo && l && texto.trim() ? (['receita', 'alimento'] as const) : []);
  const total = $derived((l?.length ?? 0) + extras.length);
  function fecha(): void {
    n++;
    l = null;
  }
  function escolhe(i: number): void {
    const a = l?.[i];
    const q = extras[i - (l?.length ?? 0)];
    const era = texto.trim();
    fecha();
    texto = '';
    if (a) onescolhe(a);
    else if (q) {
      const r = campo.getBoundingClientRect();
      onnovo!(q, era, { x: r.x, y: r.y, w: r.width, h: r.height });
    }
  }
  function tecla(e: KeyboardEvent): void {
    if (e.key === 'ArrowDown' && !l) busca('');
    else if (l && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
      vez = (vez + (e.key === 'ArrowDown' ? 1 : -1) + total) % Math.max(1, total);
      caixa?.children[vez]?.scrollIntoView({ block: 'nearest' });
    } else if (e.key === 'ArrowUp' && !texto) onsobe?.();
    else if (e.key === 'Enter' && l && total) escolhe(vez);
    else if (e.key === 'Enter' && texto.trim().length > 1) (clearTimeout(t), busca(texto));
    else if (e.key === 'Escape' && (l || texto)) (e.stopPropagation(), fecha(), (texto = ''));
    else return;
    e.preventDefault();
  }
  /** O nome com o pedaço digitado em negrito, no começo de qualquer palavra. */
  function partes(nomeDele: string): [string, boolean][] {
    const p = semAcento(texto.trim()).split(/\s+/).filter(Boolean);
    return nomeDele.split(/(?<=[\s,(-])/).flatMap((w): [string, boolean][] => {
      const b = p.find((x) => semAcento(w).startsWith(x));
      return b ? [[w.slice(0, b.length), true], [w.slice(b.length), false]] : [[w, false]];
    });
  }
  const v = (a: Alimento, k: string): string => {
    const g = a.medidas[0]?.gramas ?? 100, x = a.por_100g[k];
    return x === undefined || x === null ? '' : Math.round((x * g) / 100).toLocaleString('pt-BR');
  };
</script>

<div class="acha">
  <input bind:this={campo} {id} data-acha={marca} role="combobox" aria-expanded={Boolean(l)} aria-controls="{id}-l" aria-activedescendant={l ? `${id}-${vez}` : undefined} aria-label={nome} autocomplete="off" autocapitalize="off" placeholder={dica} bind:value={texto} oninput={digita} onkeydown={tecla} onblur={() => setTimeout(fecha, 120)} />
  {#if l}
    <div class="lista" bind:this={caixa} id="{id}-l" role="listbox" aria-label="Alimentos">
      {#each l as a, i (a.id)}
        <div id="{id}-{i}" class={['op', { vez: vez === i }]} role="option" tabindex="-1" aria-selected={vez === i} onpointerdown={(e) => { e.preventDefault(); escolhe(i); }} onpointermove={() => (vez = i)}>
          <span class="nome">{#each partes(a.nome) as [x, b], j (j)}{#if b}<b>{x}</b>{:else}{x}{/if}{/each}<small>{a.receita ? ['Receita da clínica', a.receita.minutos ? `${a.receita.minutos} min` : '', a.receita.alergenos.length ? `tem ${a.receita.alergenos.join(', ').toLowerCase()}` : ''].filter(Boolean).join(', ') : `${a.grupo}${a.proprio ? '. Da clínica' : ''}`}</small></span>
          <span class="med">{a.medidas[0] ? `1 ${medidaNo(1, a.medidas[0].nome)}, ${emGramas(a.medidas[0].gramas)}` : '100 g'}</span>
          <span class="n k">{v(a, 'kcal')}<small>kcal</small></span><span class="n">{v(a, 'proteina')}</span><span class="n">{v(a, 'carbo')}</span><span class="n">{v(a, 'gordura')}</span>
        </div>
      {/each}
      {#each extras as q, i (q)}{const j = $derived(i + l.length)}<div id="{id}-{j}" class={['op novo', { vez: vez === j }]} role="option" tabindex="-1" aria-selected={vez === j} onpointerdown={(e) => { e.preventDefault(); escolhe(j); }} onpointermove={() => (vez = j)}><span class="nome">{q === 'receita' ? 'Escrever a receita' : 'Cadastrar o alimento'} <b>{texto.trim()}</b></span></div>{/each}
      {#if !total}<p class="nada">Nada com esse nome.</p>{/if}
    </div>
  {/if}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
</div>

<style>
  .acha {
    position: relative;
  }
  input {
    width: 100%;
    height: 34px;
    padding: 0 10px;
    border: 1px solid transparent;
    border-radius: var(--r-p);
    background: none;
  }
  input::placeholder {
    color: var(--tinta-3);
  }
  input:hover {
    background: var(--nevoa);
  }
  input:focus {
    outline: none;
    border-color: var(--tinta);
    background: var(--papel);
    box-shadow: 0 0 0 3px rgb(249 181 43 / 0.35);
  }
  .lista {
    position: absolute;
    top: calc(100% + 4px);
    left: 0;
    z-index: 8;
    width: max(100%, 640px);
    max-width: calc(100vw - 48px);
    max-height: 372px;
    overflow-y: auto;
    padding: 5px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: var(--papel);
    box-shadow: var(--sombra);
    animation: surge 180ms var(--curva);
    transform-origin: 40px 0;
    scroll-margin-bottom: 24px;
  }
  .op {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 150px 62px 38px 38px 38px;
    gap: 8px;
    align-items: center;
    min-height: 42px;
    padding: 4px 10px;
    border-radius: var(--r-p);
    cursor: pointer;
  }
  .vez {
    background: var(--nevoa);
    box-shadow: inset 3px 0 0 var(--cor);
  }
  b {
    font-weight: 650;
  }
  small {
    display: block;
    color: var(--tinta-3);
    font-size: 12px;
  }
  .med,
  .n {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .n {
    text-align: right;
  }
  .k small {
    display: inline;
    margin-left: 3px;
  }
  .novo {
    display: block;
    align-content: center;
    min-height: 36px;
  }
  .nada {
    padding: 8px 10px;
    color: var(--tinta-2);
  }
  @media (pointer: coarse) {
    input {
      height: 44px;
      font-size: 16px;
    }
  }
  @media (max-width: 760px) {
    .lista {
      width: 100%;
    }
    .op {
      grid-template-columns: minmax(0, 1fr) auto;
    }
    .op .med,
    .op .n:not(.k) {
      display: none;
    }
  }
</style>
