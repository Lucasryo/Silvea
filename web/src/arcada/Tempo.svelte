<script lang="ts">
  import { lista } from '../nucleo/texto';
  import { reais } from '../nucleo/dinheiro';
  import Icone from '../pecas/Icone.svelte';
  import { nomeVisita, type Visita } from './dados';

  /** O plano é uma linha do tempo: arrastar muda a boca a cada visita. */
  interface Props { visitas: Visita[]; k: number; total: number; dinheiro: boolean; tocando: boolean; onmuda: (k: number) => void; onfilme: () => void }
  const { visitas, k, total, dinheiro, tocando, onmuda, onfilme }: Props = $props();
  const ate = $derived(visitas.slice(0, k).reduce((s, v) => s + v.val, 0));
  const diz = $derived(k ? lista(visitas[k - 1]!.it.map((x) => `${x.n}, ${x.nome.toLowerCase()}`)) : 'Arraste e veja a boca mudar a cada visita');
</script>

<div class="tempo sobe">
  <button class="toca" aria-label={tocando ? 'Parar' : 'Ver o tratamento do começo ao fim'} onclick={onfilme}><Icone nome={tocando ? 'x' : 'toca'} /></button>
  <div class="cresce">
    <p class="linha larga"><b class="corta">{diz}</b>{#if dinheiro}<span class="apoio">{k ? `${reais(ate)} de ${reais(total)}` : `${reais(total)} no plano`}</span>{/if}</p>
    <div class="trilho" style:--p={visitas.length ? k / visitas.length : 0}>
      <input type="range" min="0" max={visitas.length} step="1" value={k} aria-label="Visita do tratamento" aria-valuetext="{nomeVisita(k)}. {k ? diz : 'Como está hoje'}" oninput={(e) => onmuda(+e.currentTarget.value)} />
      <i></i><svg width="30" height="36" viewBox="0 0 30 36" aria-hidden="true"><path d="M15 34C15 34 28 23 28 14.5a13 13 0 0 0-26 0C2 23 15 34 15 34Z" fill="var(--ambar)" stroke="var(--papel)" stroke-width="3" /></svg>
    </div>
    <ol aria-hidden="true">
      {#each [0, ...visitas.map((_, i) => i + 1)] as i (i)}<li class={{ aqui: i === k, passou: i < k }} style:left="{visitas.length ? (i / visitas.length) * 100 : 0}%"><button tabindex="-1" onclick={() => onmuda(i)}>{i ? `Visita ${i}` : 'Hoje'}</button></li>{/each}
    </ol>
  </div>
</div>

<style>
  .tempo {
    display: flex;
    align-items: center;
    gap: 20px;
    padding: 10px 20px 12px 14px;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  .toca {
    display: grid;
    place-items: center;
    width: 52px;
    height: 52px;
    flex: none;
    border-radius: 50%;
    background: var(--cor);
    color: var(--sobre-cor);
    transition: transform 180ms var(--curva);
  }
  .toca:hover {
    transform: scale(1.06);
  }
  b {
    font-size: 13px;
    font-weight: 600;
  }
  .apoio {
    white-space: nowrap;
  }
  .trilho {
    position: relative;
    height: 36px;
    margin: 0 15px;
  }
  .trilho::before,
  i {
    content: '';
    position: absolute;
    left: -15px;
    right: -15px;
    top: 13px;
    height: 10px;
    border-radius: 5px;
    background: var(--linha-forte);
  }
  i {
    right: auto;
    width: calc(var(--p) * (100% + 30px));
    background: var(--cor);
    transition: width 420ms var(--curva);
  }
  svg {
    position: absolute;
    left: calc(var(--p) * 100%);
    top: 0;
    margin-left: -15px;
    pointer-events: none;
    filter: drop-shadow(0 3px 5px rgb(20 20 22 / 0.25));
    transition: left 420ms var(--curva);
  }
  input {
    position: absolute;
    z-index: 1;
    inset: -5px -15px;
    width: calc(100% + 30px);
    height: var(--alvo);
    margin: 0;
    opacity: 0;
    cursor: grab;
  }
  input:focus-visible ~ svg {
    outline: 2px solid var(--cor);
    outline-offset: 2px;
    border-radius: var(--r);
  }
  ol {
    position: relative;
    height: 22px;
    margin: 0 15px;
  }
  li {
    position: absolute;
    transform: translateX(-50%);
    font-size: 12.5px;
    color: var(--tinta-3);
    white-space: nowrap;
  }
  li:first-child {
    transform: translateX(-15px);
  }
  li:last-child:not(:first-child) {
    transform: translateX(calc(-100% + 15px));
  }
  .aqui {
    color: var(--link);
    font-weight: 600;
  }
  @media (pointer: coarse) {
    li button {
      margin: -2px -10px -14px;
      padding: 2px 10px 14px;
    }
  }
  @media (max-width: 600px) {
    .tempo {
      gap: 12px;
      padding-right: 14px;
    }
    .toca {
      width: var(--alvo);
      height: var(--alvo);
    }
    .linha {
      display: block;
    }
    .corta {
      display: block;
    }
    .aqui ~ li:not(:last-child),
    li:not(.aqui, :first-child, :last-child) {
      visibility: hidden;
    }
  }
</style>
