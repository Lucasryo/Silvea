<script lang="ts">
  import type { Fonte } from '../dinheiro/fonte.svelte';
  import type { Guia } from '../dinheiro/tipos';
  import Tubo from '../dinheiro/Tubo.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import PopGuia from './PopGuia.svelte';
  import { GUIAS, prazo, urgencia } from './regra';

  /** As guias dos convênios, na ordem do que acaba primeiro. */
  const { f }: { f: Fonte<Guia[]> } = $props();
  let pop = $state.raw<{ g: Guia; de: Origem } | null>(null);
  const cols = $derived(GUIAS.map((c) => ({ ...c, v: (f.dado ?? []).filter((g) => g.situacao === c.v).sort((a, b) => urgencia(b, sessao.hoje) - urgencia(a, sessao.hoje)) })));
  const maior = $derived(Math.max(1, ...cols.map((c) => c.v.length)));
  const ACAO: Record<string, string> = { pedida: 'Anotar a resposta', autorizada: 'Ver a guia', negada: 'Ver o que fazer', vencida: 'Ver a guia' };
</script>

{#if f.dado}
  <div class="cols">
    {#each cols as c, k (c.t)}
      <section aria-label="{c.t}: {plural(c.v.length, 'guia', 'guias')}">
        <Tubo p={c.v.length / maior} cor={c.cor} alto={12} />
        <h2>{c.t}<b>{c.v.length}</b></h2>
        <ul>
          {#each c.v as g, i (g.id)}
            {const p = $derived(prazo(g, sessao.hoje))}
            <li class="cartao carta sobe" style:--i={Math.min(i + k, 9)}>
              <h3><Pessoa id={g.paciente.id} nome={g.paciente.nome} /></h3>
              <p class="apoio">{g.descricao}</p>
              <p class="conv">{g.convenio.nome}</p>
              {#if g.sessoes && g.situacao !== 'pedida'}
                <div class="sess" role="img" aria-label="{g.usadas} de {g.sessoes} sessões usadas">{#if g.sessoes <= 20}{#each Array.from({ length: g.sessoes }, (_, n) => n) as n (n)}<i class={{ foi: n < g.usadas }}></i>{/each}{:else}<Tubo p={g.usadas / g.sessoes} alto={8} />{/if}</div>
                <p class="miudo">{g.usadas} de {plural(g.sessoes, 'sessão usada', 'sessões usadas')}</p>
              {/if}
              <span class="etiqueta {p.tom}">{p.t}</span>
              <button class="bt todo" onclick={(e) => (pop = { g, de: origemDe(e) })}>{ACAO[g.situacao]}</button>
            </li>
          {:else}<li class="vazia">{c.vazio}</li>{/each}
        </ul>
      </section>
    {/each}
  </div>
{:else if f.erro}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt tinta" onclick={f.busca}>Tentar de novo</button></Vazio>{/if}

{#if pop}{#key pop.g.id}<PopGuia g={f.dado?.find((x) => x.id === pop!.g.id) ?? pop.g} de={pop.de} onfecha={() => (pop = null)} onmudou={f.busca} />{/key}{/if}

<style>
  .cols {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 16px;
    align-items: start;
  }
  h2 {
    display: flex;
    justify-content: space-between;
    margin: 10px 2px 14px;
    font-size: 14px;
  }
  h2 b {
    font-size: 18px;
    font-weight: 600;
    line-height: 1;
  }
  ul {
    display: grid;
    gap: 12px;
  }
  li {
    padding: 14px;
  }
  li:hover:not(.vazia) {
    border-color: var(--linha-forte);
  }
  .conv {
    margin-bottom: 10px;
    font-size: 13px;
  }
  .sess {
    display: flex;
    gap: 3px;
    margin-bottom: 4px;
  }
  .sess i {
    flex: 1;
    height: 8px;
    border-radius: 4px;
    background: var(--linha);
  }
  .sess .foi {
    background: var(--cor);
  }
  .etiqueta {
    margin-top: 8px;
    white-space: normal;
  }
  .bt {
    margin-top: 12px;
    font-size: 13px;
  }
  .vazia {
    padding: 14px 2px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  @media (max-width: 1100px) {
    .cols {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      row-gap: 28px;
    }
  }
  @media (max-width: 620px) {
    .cols {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
