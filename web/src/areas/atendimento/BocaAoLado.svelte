<script lang="ts">
  import { alta, BAIXO, CIMA, manchete, nomeVisita, nVisitas, precisa, resumo, TODOS, tomDe, olha, visitas } from '../../arcada/dados';
  import type { ArcadaApi } from '../../nucleo/tipos';

  /** Ao lado do texto do dentista: o que a boca pede e em que visita cada coisa entra. Tocar abre a boca em 3D. */
  const { boca, onvai }: { boca: ArcadaApi; onvai: () => void } = $props();
  const pedem = $derived(TODOS.filter((n) => precisa(n, boca.dentes[n])));
  const plano = $derived(visitas(boca.plano, null));
  const sem = $derived(pedem.filter((n) => !boca.plano.some((p) => p.n === n)));
</script>

<header class="linha larga"><h2>{manchete(pedem.length)}</h2><button class="bt solto" onclick={onvai}>Ver a boca</button></header>
<div class="fileiras" aria-hidden="true">
  {#each [CIMA, BAIXO] as l, k (k)}<div>{#each l as n (n)}<i class={[tomDe(n, olha(boca.dentes[n])), { falta: boca.dentes[n]?.falta }]}></i>{/each}</div>{/each}
</div>
{#if pedem.length}
  <ul>{#each pedem.slice(0, 6) as n, i (n)}<li class="sobe" style:--i={i}><b>{n}</b><span class="cresce">{alta(resumo(n, boca.dentes[n]))}</span>{#if sem.includes(n)}<small>sem caminho</small>{/if}</li>{/each}</ul>
  {#if pedem.length > 6}<p class="miudo">Mais {pedem.length - 6} na boca.</p>{/if}
{:else}<p class="apoio">Nada marcado que peça cuidado.</p>{/if}
{#if plano.length}
  <h3>O plano <small>{nVisitas(plano.length)}</small></h3>
  <ul>{#each plano.slice(0, 4) as v, i (i)}<li><span class="quando">{nomeVisita(i + 1)}</span><span class="cresce">{v.it.map((x) => `${x.n}, ${x.nome.toLowerCase()}`).join('. ')}</span></li>{/each}</ul>
{/if}

<style>
  h2 {
    font-size: 15px;
  }
  h3 {
    display: flex;
    justify-content: space-between;
    margin-top: 16px;
    font-size: 13px;
  }
  small {
    color: var(--tinta-3);
    font-size: 12.5px;
    font-weight: 400;
  }
  header .bt {
    margin-right: -10px;
    color: var(--link);
  }
  .fileiras {
    display: grid;
    gap: 4px;
    margin: 10px 0 8px;
  }
  .fileiras div {
    display: grid;
    grid-template-columns: repeat(16, 1fr);
    gap: 3px;
  }
  i {
    height: 20px;
    border: 1px solid var(--linha-forte);
    border-radius: 4px;
    background: var(--papel);
  }
  i.tem {
    background: var(--linha-forte);
  }
  i.novo,
  i.pede {
    border-color: transparent;
    background: var(--ambar);
  }
  i.falta {
    border-style: dashed;
    border-color: var(--tinta-3);
    background: none;
  }
  li {
    display: flex;
    align-items: baseline;
    gap: 10px;
    padding: 7px 0;
    font-size: 13px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  b {
    width: 22px;
    font-variant-numeric: tabular-nums;
  }
  .quando {
    flex: none;
    width: 104px;
    color: var(--tinta-2);
  }
</style>
