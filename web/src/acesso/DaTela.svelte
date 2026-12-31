<script lang="ts">
  import { tick } from 'svelte';
  import Grupo from '../config/Grupo.svelte';
  import { lembrada, muda, type Tela } from '../nucleo/tela';

  /** Cada escolha é a tela em miniatura, nas cores de verdade. A nova se abre como a gota, do ponto do toque. */
  const OPCOES: { v: Tela; t: string; diz: string }[] = [
    { v: 'clara', t: 'Clara', diz: 'O jeito de sempre' },
    { v: 'escura', t: 'Escura', diz: 'Para sala com pouca luz' },
    { v: 'aparelho', t: 'Como o aparelho', diz: 'Escurece quando ele escurece' },
  ];
  let vale = $state(lembrada());
  let caixa = $state<HTMLElement>();
  async function escolhe(v: Tela, no: HTMLElement, x?: number, y?: number): Promise<void> {
    if (v === vale) return;
    const raiz = document.documentElement;
    const troca = async (): Promise<void> => {
      vale = v;
      muda(v);
      await tick();
    };
    if (!('startViewTransition' in document) || matchMedia('(prefers-reduced-motion: reduce)').matches) return void troca();
    const r = no.getBoundingClientRect();
    raiz.style.setProperty('--vx', `${x || r.left + r.width / 2}px`);
    raiz.style.setProperty('--vy', `${y || r.top + r.height / 2}px`);
    raiz.classList.add('vira-tela');
    await document.startViewTransition(troca).finished.catch(() => {});
    raiz.classList.remove('vira-tela');
  }
  function anda(e: KeyboardEvent): void {
    const d = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    const i = (OPCOES.findIndex((o) => o.v === vale) + d + OPCOES.length) % OPCOES.length;
    const no = caixa!.querySelectorAll<HTMLElement>('button')[i]!;
    no.focus();
    void escolhe(OPCOES[i]!.v, no);
  }
</script>

{#snippet mini(tom: string)}<span class={['mini', tom]}><i class="lado"></i><i class="topo"></i><i class="um"></i><i class="dois"></i><i class="fim"></i><i class="gota"></i></span>{/snippet}

<Grupo id="cores" titulo="Tela" sub="Vale só neste aparelho. O papel sai sempre claro">
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div class="tres" bind:this={caixa} role="radiogroup" aria-label="Tela clara ou escura" onkeydown={anda}>
    {#each OPCOES as o (o.v)}
      <button type="button" role="radio" aria-checked={o.v === vale} tabindex={o.v === vale ? 0 : -1} onclick={(e) => escolhe(o.v, e.currentTarget, e.clientX, e.clientY)}>
        <span class="quadro" aria-hidden="true">{#if o.v !== 'escura'}{@render mini('sempre-claro')}{/if}{#if o.v !== 'clara'}{@render mini(o.v === 'escura' ? 'sempre-escuro' : 'sempre-escuro meia')}{/if}</span>
        <span class="diz"><b>{o.t}</b><small>{o.diz}</small></span>
      </button>
    {/each}
  </div>
</Grupo>

<style>
  .tres {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
    padding: 14px;
  }
  button {
    display: grid;
    align-content: start;
    gap: 10px;
    padding: 8px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    transition: transform 200ms var(--curva), border-color 160ms, box-shadow 200ms, background-color 160ms;
  }
  button:hover {
    transform: translateY(-2px);
    border-color: var(--linha-forte);
    box-shadow: var(--sombra);
  }
  [aria-checked='true'] {
    border-color: var(--cor);
    background: var(--suave);
  }
  .quadro {
    position: relative;
    display: block;
    aspect-ratio: 16 / 9;
    border-radius: var(--r);
    overflow: hidden;
  }
  .mini {
    position: absolute;
    inset: 0;
    border: 1px solid var(--linha-forte);
    border-radius: inherit;
    background: var(--papel);
  }
  .meia {
    clip-path: polygon(62% 0, 100% 0, 100% 100%, 38% 100%);
  }
  .mini i {
    position: absolute;
    border-radius: 4px;
  }
  .mini .lado {
    inset: 0 auto 0 0;
    width: 20%;
    border-radius: 0;
    background: var(--bandeja);
    border-right: 1px solid var(--linha);
  }
  .topo {
    left: 27%;
    top: 14%;
    width: 24%;
    height: 7%;
    background: var(--tinta);
  }
  .um,
  .dois,
  .mini .fim {
    left: 27%;
    right: 7%;
    height: 15%;
    border: 1px solid var(--linha);
    background: linear-gradient(90deg, transparent 6%, var(--tinta-3) 6% 42%, transparent 42%) center / 100% 3px no-repeat, var(--nevoa);
  }
  .um {
    top: 32%;
    border-left: 3px solid var(--pasta-1);
  }
  .dois {
    top: 52%;
    border-left: 3px solid var(--pasta-5);
  }
  .mini .fim {
    display: block;
    top: 72%;
    padding: 0;
    border-left: 3px solid var(--pasta-7);
  }
  .mini .gota {
    right: 7%;
    top: 11%;
    width: 17%;
    height: 12%;
    background: var(--cor);
  }
  .diz {
    padding: 0 4px 4px;
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
    line-height: 1.35;
  }
  @media (max-width: 560px) {
    .tres {
      gap: 8px;
      padding: 8px;
    }
    button {
      padding: 5px;
    }
    small {
      display: none;
    }
    b {
      font-size: 13px;
      line-height: 1.25;
    }
  }
  :global(.vira-tela)::view-transition-old(root) {
    animation: none;
  }
  :global(.vira-tela)::view-transition-new(root) {
    animation: abre-tela 520ms var(--curva);
    mix-blend-mode: normal;
  }
  @keyframes -global-abre-tela {
    from {
      clip-path: circle(0 at var(--vx) var(--vy));
    }
    to {
      clip-path: circle(150vmax at var(--vx) var(--vy));
    }
  }
</style>
