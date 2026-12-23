<script lang="ts">
  import { untrack } from 'svelte';
  import { le, recado } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Lista } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Cita from './Cita.svelte';
  import { cada, type Resposta, type Roteiro } from './dados';
  import type { Dados } from './dados.svelte';
  import PopRoteiro from './PopRoteiro.svelte';
  import Responde from './Responde.svelte';

  /** As perguntas da norma e as da clínica, com o que a última resposta deixou por fazer. */
  const { d }: { d: Dados } = $props();
  const configura = sessao.pode('ConfigurarModulos');
  let v = $state.raw<Roteiro[] | null>(null);
  let erro = $state('');
  type Aberto = { q: 'responde'; r: Roteiro; de: Origem } | { q: 'ver'; r: Roteiro; ultima: Resposta; de: Origem } | { q: 'monta'; r: Roteiro | null; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  async function busca(): Promise<void> {
    try {
      v = (await le<Lista<Roteiro>>('/listas')).itens;
      erro = '';
      const q = rota.parametros.get('responde');
      if (q) {
        rota.vai('/vigilancia/roteiros', true);
        const r = v.find((x) => x.id === q);
        if (r) pop = { q: 'responde', r, de: origemDe(null) };
      }
    } catch (e) {
      erro = recado(e);
    }
  }
  $effect(() => {
    void d.vez;
    untrack(() => void busca());
  });
  async function verUltima(r: Roteiro, de: Origem): Promise<void> {
    try {
      const u = (await le<Lista<Resposta>>(`/listas/respostas?lista=${r.id}`)).itens[0];
      if (u) pop = { q: 'ver', r, ultima: u, de };
    } catch (e) {
      erro = recado(e);
    }
  }
  const quando = (r: Roteiro): string => (r.ultima ? diaFalado(partes(r.ultima.quando, sessao.fuso).dia, sessao.hoje) : '');
  const daNorma = $derived((v ?? []).filter((r) => !r.da_casa));
  const daCasa = $derived((v ?? []).filter((r) => r.da_casa));
</script>

{#snippet linha(r: Roteiro, k: number)}
  <li class="sobe" style:--i={k}>
    <div class="cresce">
      <h3>{r.nome}{#if !r.ativo}<span class="etiqueta">fora de uso</span>{/if}</h3>
      <p class="apoio">{[plural(r.itens.length, 'pergunta', 'perguntas'), r.cada_dias && cada(r.cada_dias), r.vale].filter(Boolean).join('. ').replace(/\.$/, '')}.</p>
      {#if r.norma}<Cita norma={r.norma} />{/if}
    </div>
    {#if r.ultima}<button class="ultima" onclick={(e) => verUltima(r, origemDe(e))}><b>{r.ultima.nao ? `${plural(r.ultima.nao, 'item', 'itens')} fora de ordem` : 'Tudo em ordem'}</b><small>{alta(quando(r))}, por {r.ultima.por.nome}</small></button>{:else}<span class="ultima"><small>Nunca respondido</small></span>{/if}
    <div class="linha botoes">{#if r.da_casa && configura}<button class="bt" onclick={(e) => (pop = { q: 'monta', r, de: origemDe(e) })}>Mudar</button>{/if}{#if r.ativo}<button class="bt" onclick={(e) => (pop = { q: 'responde', r, de: origemDe(e) })}>Responder</button>{/if}</div>
  </li>
{/snippet}

{#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
{#if v}
  <div class="linha larga alto"><h2>Da clínica</h2>{#if configura}<button class="bt tinta" onclick={(e) => (pop = { q: 'monta', r: null, de: origemDe(e) })}>Montar roteiro</button>{/if}</div>
  {#if daCasa.length}<ul>{#each daCasa as r, k (r.id)}{@render linha(r, k)}{/each}</ul>{:else}<p class="apoio nada">{configura ? 'Abertura da sala, limpeza da copa, conferência do carrinho. Escreva como a equipe fala e diga de quantos em quantos dias.' : 'A gerência ainda não montou nenhum.'}</p>{/if}
  <h2 class="sep">Da norma</h2>
  <ul>{#each daNorma as r, k (r.id)}{@render linha(r, daCasa.length + k)}{/each}</ul>
  <p class="miudo fim">Estes roteiros resumem o que a norma pede e não valem como licença. Quem confirma o que se aplica a esta clínica é o responsável técnico e a vigilância da cidade.</p>
{:else if !erro}<Osso n={5} alto={72} />{/if}

{#if pop?.q === 'monta'}<PopRoteiro r={pop.r} de={pop.de} onmudou={() => void d.busca()} onfecha={() => (pop = null)} />
{:else if pop}{#key pop}<Responde r={pop.r} pronta={pop.q === 'ver' ? pop.ultima : null} de={pop.de} onmudou={() => void d.busca()} onfecha={() => (pop = null)} />{/key}{/if}

<style>
  .alto {
    min-height: var(--alvo-g);
  }
  h2 {
    font-size: 16px;
  }
  .sep {
    margin-top: 28px;
  }
  li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 220px auto;
    align-items: center;
    gap: 8px 20px;
    min-height: 74px;
    padding: 12px 0;
    border-bottom: 1px solid var(--linha);
  }
  h3 .etiqueta {
    margin-left: 8px;
  }
  .ultima b,
  .ultima small {
    display: block;
  }
  .ultima b {
    font-weight: 600;
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-decoration-thickness: 2px;
    text-underline-offset: 4px;
  }
  small {
    margin-top: 2px;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .botoes {
    justify-content: flex-end;
    min-width: 176px;
  }
  .nada {
    max-width: 560px;
    padding: 10px 0;
  }
  .fim {
    max-width: 640px;
    margin-top: 16px;
  }
  @media (max-width: 760px) {
    li {
      grid-template-columns: minmax(0, 1fr);
    }
    button.ultima {
      min-height: 44px;
    }
    .botoes {
      min-width: 0;
    }
    .botoes .bt {
      flex: 1;
    }
  }
</style>
