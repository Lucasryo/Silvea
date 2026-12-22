<script lang="ts">
  import Grupo from '../config/Grupo.svelte';
  import type { PessoaDaEquipe } from '../gestao/tipos';
  import { CARGOS } from '../modulos/regra';
  import { sessao } from '../nucleo/sessao.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Rosto from '../pecas/Rosto.svelte';
  import type { Atende, Casa } from './passos';

  /** Duas listas: quem tem agenda e quem entra no sistema. Quase sempre a mesma pessoa está nas duas, e uma puxa a outra. */
  interface Props { casa: Casa; onatende: (a: Atende) => void; onpessoa: (p: PessoaDaEquipe) => void }
  const { casa, onatende, onpessoa }: Props = $props();
  let pop = $state.raw<{ q: 'pessoa'; de: Origem } | { q: 'atende'; de: Origem; quem: PessoaDaEquipe | null } | null>(null);
  let veio = $state.raw<PessoaDaEquipe | null>(null);
  const atendem = $derived(casa.atendem.filter((a) => a.ativo));
  const dentro = $derived(casa.equipe.filter((p) => p.ativo));
  const livres = $derived(dentro.filter((p) => (p.cargo === 'Profissional' || p.cargo === 'Enfermagem') && !casa.atendem.some((a) => a.usuario?.id === p.id)));
  const cargo = (c: string): string => CARGOS.find((x) => x.v === c)?.t ?? c;
</script>

<div class="pilha">
  <Grupo titulo="Quem atende" sub="Uma coluna na agenda para cada um">
    {#snippet acao()}<button class="bt" onclick={(e) => (pop = { q: 'atende', de: origemDe(e), quem: livres[0] ?? null })}><Icone nome="mais" t={16} />Pôr na agenda</button>{/snippet}
    {#each atendem as a, i (a.id)}<div class="gente surge"><i style:background="var(--pasta-{(i % 8) + 1})"></i><span class="cresce"><b>{a.nome}</b><small>{a.conselho ?? 'Sem registro no conselho ainda'}</small></span>{#if !a.usuario}<small>Não entra no sistema</small>{/if}</div>
    {:else}<p class="nada">Ninguém ainda. Sem isto a agenda não tem onde marcar.</p>{/each}
  </Grupo>
  <Grupo titulo="Quem entra no sistema" sub="Cada um com a própria senha">
    {#snippet acao()}<button class="bt" onclick={(e) => (pop = { q: 'pessoa', de: origemDe(e) })}><Icone nome="mais" t={16} />Dar acesso</button>{/snippet}
    {#each dentro as p (p.id)}<div class="gente surge"><Rosto nome={p.nome} t={30} /><span class="cresce"><b>{p.nome}{p.id === sessao.eu?.usuario.id ? ', você' : ''}</b><small>{cargo(p.cargo)}</small></span>{#if livres.includes(p)}<button class="bt solto" onclick={(e) => (pop = { q: 'atende', de: origemDe(e), quem: p })}>Pôr na agenda</button>{/if}</div>{/each}
  </Grupo>
</div>

{#if pop?.q === 'atende'}{#await import('../cadastro/PopAtende.svelte') then { default: PopAtende }}<PopAtende {livres} comeca={pop.quem} de={pop.de} onfecha={() => (pop = null)} onpronto={onatende} />{/await}
{:else if pop}
  {const de = $derived(pop.de)}
  <!-- Deu acesso a quem atende: a próxima pergunta é a agenda dessa pessoa. -->
  {#await import('../acesso/PopPessoa.svelte') then { default: PopPessoa }}<PopPessoa {de} onpronto={(p) => { veio = p; onpessoa(p); }} onfecha={() => { const p = veio; veio = null; pop = p && (p.cargo === 'Profissional' || p.cargo === 'Enfermagem') ? { q: 'atende', de, quem: p } : null; }} />{/await}
{/if}

<style>
  .gente {
    display: flex;
    align-items: center;
    gap: 11px;
    min-height: 54px;
    padding: 8px 14px;
  }
  .gente + .gente {
    border-top: 1px solid var(--linha);
  }
  i {
    width: 4px;
    height: 30px;
    flex: none;
    border-radius: 2px;
  }
  b,
  .cresce small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .nada {
    padding: 16px 14px;
    color: var(--tinta-2);
  }
</style>
