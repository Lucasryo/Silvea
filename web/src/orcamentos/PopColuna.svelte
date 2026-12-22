<script lang="ts">
  import type { Coluna, OrcamentoCurto, Quadro } from '../dinheiro/tipos';
  import Tubo from '../dinheiro/Tubo.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { plural } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { COLUNAS } from './regra';
  /** Por dentro da soma: de quem ela é feita. */
  const { q, c, de, onfecha, onver }: { q: Quadro; c: Coluna; de: Origem; onfecha: () => void; onver: (o: OrcamentoCurto, de: Origem) => void } = $props();
  const col = $derived(COLUNAS.find((x) => x.v === c)!);
  const v = $derived([...q[c]].sort((a, b) => b.a_pagar - a.a_pagar));
  const maior = $derived(Math.max(1, ...v.map((o) => o.a_pagar)));
  const s = $derived(q.somas[c]);
</script>

<Pop titulo="{col.t}: {reais(s.valor)}" sub={s.esperado ? `Pesando a chance de cada um, o provável é ${reais(s.esperado)}.` : plural(s.n, 'orçamento', 'orçamentos')} {de} largura={400} {onfecha}>
  {#snippet children(fecha)}
    <ul>
      {#each v as o, i (o.id)}
        <li class="sobe" style:--i={Math.min(i, 10)}><button data-foco={i === 0 || undefined} onclick={(e) => { const d = origemDe(e); fecha(); setTimeout(() => onver(o, d), 160); }}>
          <span class="linha larga"><b class="corta">{o.paciente.nome}</b><b>{reais(o.a_pagar)}</b></span><small class="corta">{o.titulo}</small><Tubo p={o.a_pagar / maior} cor={col.cor} alto={8} /></button></li>
      {:else}<li class="apoio">{col.vazio}</li>{/each}
    </ul>
    {#if s.n > v.length}<p class="miudo">A soma conta os {s.n}. Aqui estão os {v.length} primeiros.</p>{/if}
  {/snippet}
</Pop>

<style>
  ul {
    display: grid;
    gap: 4px;
    margin-inline: -10px;
  }
  button {
    display: grid;
    gap: 4px;
    width: 100%;
    padding: 8px 10px 12px;
    border-radius: var(--r);
  }
  button:hover {
    background: var(--nevoa);
  }
  b {
    font-weight: 600;
    white-space: nowrap;
  }
  small {
    font-size: 13px;
    color: var(--tinta-2);
  }
</style>
