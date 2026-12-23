<script lang="ts">
  import { SISTEMAS, type Jeito } from '../areas/sistemas';
  import type { AreaId } from '../areas/tipos';
  import Miniatura from './Miniatura.svelte';
  import { JEITO, TIPOS } from './tipos';

  /** O tipo de sistema da clínica: escolhe à esquerda e vê ele montado à direita. A primeira área é a principal, e a tela diz isso. */
  interface Props { valor: AreaId[]; jeito: Jeito; clinica?: string; fora?: string[]; usa?: string[]; onmuda: (a: AreaId[]) => void; onjeito: (j: Jeito) => void }
  const { valor, jeito, clinica = '', fora = [], usa = [], onmuda, onjeito }: Props = $props();
  const JEITOS: Jeito[] = ['equipe', 'sozinho'];
  const principal = $derived(valor[0]);
  const outras = $derived(valor.slice(1));
  /** Tocar numa que já vinha junto só a põe na frente. Tocar numa nova troca a principal. */
  const escolhe = (a: AreaId): void => void (a === principal || onmuda(outras.includes(a) ? [a, ...valor.filter((x) => x !== a)] : [a, ...outras]));
  const junta = (a: AreaId): void => onmuda(outras.includes(a) ? valor.filter((x) => x !== a) : [...valor, a]);
  function anda(e: KeyboardEvent): void {
    const passo = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
    if (!passo) return;
    e.preventDefault();
    const bs = [...(e.currentTarget as HTMLElement).querySelectorAll('button')];
    const b = bs[(bs.indexOf(e.target as HTMLButtonElement) + passo + bs.length) % bs.length]!;
    b.focus();
    b.click();
  }
</script>

<div class="cabe">
  <div class="escolha">
    <!-- svelte-ignore a11y_interactive_supports_focus -->
    <div class="tipos" role="radiogroup" aria-label="Sistema da clínica" onkeydown={anda}>
      {#each TIPOS as a, i (a)}<button type="button" role="radio" aria-checked={a === principal} tabindex={a === principal || (!principal && !i) ? 0 : -1} data-foco={a === principal || (!principal && !i) || undefined} onclick={() => escolhe(a)}><b>{SISTEMAS[a].nome}</b>{#if a === principal && outras.length}<small class="surge">principal</small>{:else if outras.includes(a)}<small class="surge">também</small>{/if}</button>{/each}
    </div>
    {#if principal}<Miniatura areas={valor} {jeito} {clinica} {fora} {usa} />
    {:else}<div class="espera"><p>Escolha um tipo e o sistema dela se monta aqui.</p></div>{/if}
  </div>
  {#if principal}<div class="resto surge">
    <div><h3 id="jeito">Como trabalha?</h3>
      <!-- svelte-ignore a11y_interactive_supports_focus -->
      <div class="jeitos" role="radiogroup" aria-labelledby="jeito" onkeydown={anda}>{#each JEITOS as j (j)}<button type="button" class={['pilula', { sim: j === jeito }]} role="radio" aria-checked={j === jeito} tabindex={j === jeito ? 0 : -1} onclick={() => j === jeito || onjeito(j)}>{JEITO[j].t}</button>{/each}</div>
      <p class="apoio">{JEITO[jeito].faz}</p></div>
    <div><h3>Também atende</h3>
      <div class="jeitos">{#each TIPOS.filter((a) => a !== principal) as a (a)}<button type="button" class={['pilula', { sim: outras.includes(a) }]} aria-pressed={outras.includes(a)} onclick={() => junta(a)}>{SISTEMAS[a].nome}</button>{/each}</div>
      {#if outras.length}<p class="apoio surge">{SISTEMAS[principal].nome} continua a principal: dela vêm as palavras do sistema. Quem atende abre só o da própria profissão.</p>{/if}</div>
  </div>{/if}
</div>

<style>
  .cabe {
    container: tipo / inline-size;
    min-width: 0;
  }
  .escolha {
    display: grid;
    grid-template-columns: 216px minmax(0, 1fr);
    gap: 22px;
    align-items: start;
  }
  .tipos {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  .tipos button {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    width: 100%;
    min-height: 41px;
    padding: 4px 13px;
    box-shadow: inset 0 0 0 var(--cor);
    outline-offset: -2px;
    transition: background-color 160ms, box-shadow 280ms var(--curva);
  }
  .tipos button + button {
    border-top: 1px solid var(--linha);
  }
  .tipos button:hover {
    background: var(--nevoa);
  }
  .tipos [aria-checked='true'] {
    background: var(--suave);
    box-shadow: inset 3px 0 0 var(--cor);
  }
  b {
    font-weight: 500;
  }
  [aria-checked='true'] b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .espera {
    display: grid;
    place-items: center;
    min-height: 410px;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r-g);
    color: var(--tinta-2);
    text-align: center;
  }
  .resto {
    display: grid;
    grid-template-columns: 216px minmax(0, 1fr);
    gap: 22px;
    margin-top: 20px;
  }
  .resto > div {
    display: grid;
    align-content: start;
    gap: 8px;
  }
  h3 {
    font-size: 14px;
    font-weight: 600;
  }
  .jeitos {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  @container tipo (max-width: 680px) {
    .escolha,
    .resto {
      grid-template-columns: minmax(0, 1fr);
      gap: 16px;
    }
    .tipos {
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .tipos button:nth-child(2) {
      border-top: 0;
    }
    .tipos button:nth-child(even) {
      border-left: 1px solid var(--linha);
    }
    .espera {
      min-height: 120px;
    }
  }
  @media (pointer: coarse) {
    .tipos button {
      min-height: 44px;
    }
  }
</style>
