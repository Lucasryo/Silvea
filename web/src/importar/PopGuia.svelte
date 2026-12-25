<script lang="ts">
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { guiaDe, GUIAS, OUTRO } from './mudanca';

  /** Como tirar os dados do sistema antigo. A Silvea nunca pede a senha de lá: quem exporta é a clínica. */
  const { fonte, de, onfecha, onescolhe, oncarta }: { fonte: string; de: Origem; onfecha: () => void; onescolhe: (nome: string) => void; oncarta: (de: Origem) => void } = $props();
  const g = $derived(guiaDe(fonte));
</script>

<Pop capa="traz" titulo="Como pedir o arquivo" sub="Quem exporta é você. Nunca pedimos a senha de lá." {de} tipo="centro" largura={460} {onfecha}>
  {#snippet children()}
    <div class="pilha">
      <div class="linha quebra" role="group" aria-label="De qual sistema">{#each [...GUIAS, OUTRO] as x (x.nome)}<button class="pilula" aria-pressed={g === x} onclick={() => onescolhe(x === OUTRO ? '' : x.nome)}>{x.nome}</button>{/each}</div>
      {#key g}<ol>{#each g.passos as p, i (p)}<li class="sobe" style:--i={i}><i>{i + 1}</i><span>{p}</span></li>{/each}</ol>{/key}
      {#if g.dica}<p class="apoio">{g.dica}</p>{/if}
      <section>
        <h3>Eles demoram ou dizem que não dá?</h3>
        <p class="apoio">Mande um pedido por escrito. A carta sai no papel da clínica, diz o que você precisa, em que formato e até quando, com a lei que vale para isto.</p>
        <button class="bt" onclick={(e) => { const r = e.currentTarget.getBoundingClientRect(); oncarta({ x: r.x, y: r.y, w: r.width, h: r.height }); }}>Ver a carta pronta</button>
      </section>
    </div>
  {/snippet}
</Pop>

<style>
  ol {
    display: grid;
    gap: 12px;
  }
  li {
    display: flex;
    gap: 12px;
    line-height: 1.5;
  }
  li i {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    flex: none;
    border: 1.5px solid var(--cor);
    border-radius: 50%;
    font-size: 12.5px;
    font-style: normal;
    font-weight: 600;
  }
  section {
    display: grid;
    gap: 8px;
    justify-items: start;
    padding: 14px 16px 16px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
</style>
