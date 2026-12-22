<script lang="ts">
  import type { Direcao } from '../dinheiro/tipos';
  import { reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { plural } from '../nucleo/texto';
  /** Orçamentos sem resposta ou guias sem autorização: a mesma lista curta, com a porta para resolver. */
  const { d, qual, de, onfecha }: { d: Direcao; qual: 'parados' | 'guias'; de: Origem; onfecha: () => void } = $props();
  const g = $derived(d.autorizacoes);
  const v = $derived(qual === 'parados' ? d.orcamentos_parados.maiores.map((o) => ({ id: o.id, b: o.paciente, s: o.titulo, v: reais(o.valor), dias: o.dias })) : g.mais_antigas.map((o) => ({ id: o.id, b: o.paciente, s: `${o.descricao}, ${o.convenio}`, v: '', dias: o.dias })));
</script>

<Pop titulo={qual === 'parados' ? `${plural(d.orcamentos_parados.n, 'orçamento parado', 'orçamentos parados')}` : 'Autorizações'} sub={qual === 'parados' ? `${reais(d.orcamentos_parados.valor)} enviados há mais de 15 dias, sem resposta. Os maiores:` : [g.esperando && `${g.esperando} esperando resposta`, g.negadas && `${plural(g.negadas, 'negada', 'negadas')}`, g.vencendo && `${g.vencendo} perto de vencer`].filter(Boolean).join(', ')} largura={420} {de} {onfecha}>
  {#snippet children()}
    <ul>{#each v as o, i (o.id)}<li class="sobe" style:--i={i}><button disabled={qual === 'guias'} onclick={() => rota.vai(`/orcamentos/${o.id}`)}><span class="cresce"><b class="corta">{o.b}</b><small class="corta">{o.s}</small></span><span class="fim">{#if o.v}<b>{o.v}</b>{/if}<small>há {plural(o.dias, 'dia', 'dias')}</small></span></button></li>{:else}<li class="apoio">Nada parado.</li>{/each}</ul>
    <button class="bt tinta todo" data-foco onclick={() => rota.vai(qual === 'parados' ? '/orcamentos' : '/orcamentos/autorizacoes')}>{qual === 'parados' ? 'Abrir o quadro' : 'Cuidar das autorizações'}</button>
  {/snippet}
</Pop>

<style>
  ul {
    margin: 4px 0 16px;
  }
  li button {
    display: flex;
    align-items: center;
    gap: 14px;
    width: calc(100% + 20px);
    margin: 0 -10px;
    padding: 9px 10px;
    border-radius: var(--r);
    color: var(--tinta);
  }
  li button:hover:not(:disabled) {
    background: var(--nevoa);
  }
  li button > :first-child {
    min-width: 0;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .fim {
    text-align: right;
    white-space: nowrap;
  }
</style>
