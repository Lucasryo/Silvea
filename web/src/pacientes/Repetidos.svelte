<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { untrack } from 'svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, partes } from '../nucleo/tempo';
  import { lista, plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Desfazer from '../pecas/Desfazer.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { telefone } from './diz';
  import { pacientes } from './lista.svelte';
  import PopJuntar from './PopJuntar.svelte';
  import { chaveDoPar, quemFica, type FichaCurta, type Juncao, type Par } from './repetidos';

  /** Pares que parecem a mesma pessoa. A Silvea só mostra por que desconfiou: quem decide é quem conhece o paciente. */
  let l = $state.raw<Par[] | null>(null);
  let feitas = $state.raw<Juncao[]>([]);
  let erro = $state('');
  let pop = $state.raw<{ q: 'juntar'; sai: Id; fica: Id; de: Origem } | { q: 'separar'; j: Juncao; de: Origem } | null>(null);
  async function busca(): Promise<void> {
    try {
      const [a, b] = await Promise.all([le<{ itens: Par[] }>('/repetidos'), le<{ itens: Juncao[] }>('/juncoes')]);
      l = a.itens;
      feitas = b.itens;
      pacientes.repetidos = l.length;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  untrack(() => void busca());
  const DIZ = { nome: 'nome', nascimento: 'nascimento', telefone: 'telefone' } as const;
  async function recusa(p: Par, diferentes: boolean): Promise<void> {
    const [um, outro] = [p.fichas[0].id, p.fichas[1].id];
    try {
      await pede('POST', '/repetidos/recusar', { um, outro, diferentes });
      if (diferentes) {
        l = l!.filter((x) => x !== p);
        pacientes.repetidos = l.length;
        avisos.mostra(`${p.fichas[0].nome}: são ${pal.bicho ? 'dois animais' : 'duas pessoas'}.`, () => void recusa(p, false));
      } else await busca();
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  const dia = (q: string): string => diaCheio(partes(q, sessao.fuso).dia);
  const levou = (j: Juncao): string[] => (j.levou ?? []).map((v) => `${v.nome}: ${v.quantos}`);
</script>

{#snippet lado(f: FichaCurta, iguais: Par['iguais'])}
  <div class="lado">
    <a class={{ igual: iguais.includes('nome') }} href="/pacientes/{f.id}" {@attach liga}>{f.nome}</a>
    <p><span class={{ igual: iguais.includes('nascimento') }}>{f.nascimento ? diaCheio(f.nascimento) : 'sem nascimento'}</span><span class={{ igual: iguais.includes('telefone') }}>{f.telefone ? telefone(f.telefone) : 'sem telefone'}</span></p>
    <p>{[plural(f.horarios, 'horário', 'horários'), f.com_cpf ? 'tem CPF' : 'sem CPF', `aberta em ${dia(f.criada_em)}`].join(', ')}</p>
  </div>
{/snippet}

<div class="pagina">
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>
  {:else if !l}<Osso n={3} alto={92} />
  {:else}
    {#if l.length}
      <ul class="cartao pares">
        {#each l as p, i (chaveDoPar(p))}
          <li class="sobe" style:--i={i}>
            {@render lado(p.fichas[0], p.iguais)}
            <span class="mesmo">mesmo {lista(p.iguais.map((k) => DIZ[k]))}</span>
            {@render lado(p.fichas[1], p.iguais)}
            <div class="acoes"><button class="bt solto" onclick={() => recusa(p, true)}>São {pal.bicho ? 'dois animais' : 'duas pessoas'}</button><button class="bt" onclick={(e) => (pop = { q: 'juntar', ...quemFica(...p.fichas), de: origemDe(e) })}>Comparar e juntar</button></div>
          </li>
        {/each}
      </ul>
    {:else}<Vazio titulo="Nenhuma ficha repetida" texto="Quando duas fichas tiverem o mesmo nome, telefone ou nascimento, elas aparecem aqui. Para juntar duas que você já conhece, abra uma delas e use Mais ações." />{/if}
    {#if feitas.length}
      <section>
        <h2>Já juntadas</h2>
        <table class="tabela">
          <thead><tr><th>Ficha</th><th class="larga">Quando</th><th class="larga">Por quê</th><th></th></tr></thead>
          <tbody>{#each feitas as j (j.id)}<tr>
            <td><a href="/pacientes/{j.fica.id}" {@attach liga}><span><b>{j.sai.nome}</b> foi para <b>{j.fica.nome}</b></span></a><small class="curta">{dia(j.feita_em)}, {j.feita_por}</small></td>
            <td class="larga">{dia(j.feita_em)}, {j.feita_por}</td><td class="larga">{j.desfeita_motivo ?? j.motivo}</td>
            <td class="num">{#if j.desfeita_em}<span class="etiqueta">separadas em {dia(j.desfeita_em)}</span>{:else}<button class="bt" onclick={(e) => (pop = { q: 'separar', j, de: origemDe(e) })}>Separar</button>{/if}</td>
          </tr>{/each}</tbody>
        </table>
      </section>
    {/if}
  {/if}
</div>

{#if pop?.q === 'juntar'}<PopJuntar sai={pop.sai} fica={pop.fica} de={pop.de} onfecha={() => (pop = null)} onjuntou={(id) => { void busca(); void pacientes.busca(); rota.vai(`/pacientes/${id}`); }} />
{:else if pop}
  {const j = $derived(pop.j)}
  <Desfazer titulo="Separar as fichas" sub="{j.sai.nome} e {j.fica.nome}" volta={[`A ficha de ${j.sai.nome} volta a existir sozinha`, ...levou(j)]} fica={['O que foi feito depois da junção continua na ficha que ficou']} pede="pin" acao="Separar" de={pop.de} onfecha={() => (pop = null)}
    onfaz={async ({ motivo, pin }) => { await pede('POST', `/juncoes/${j.id}/desfazer`, { versao: j.versao, motivo, pin }); avisos.mostra('As fichas estão separadas de novo.'); void busca(); void pacientes.busca(); }} />
{/if}

<style>
  .pagina {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 26px;
    max-width: 1180px;
  }
  .pares li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 170px minmax(0, 1fr) auto;
    align-items: center;
    gap: 16px;
    padding: 13px 14px 13px 18px;
  }
  .pares li + li {
    border-top: 1px solid var(--linha);
  }
  .lado {
    overflow-wrap: anywhere;
  }
  .lado a {
    font-size: 15px;
    font-weight: 600;
  }
  @media (pointer: coarse) {
    .lado a,
    td a {
      display: inline-flex;
      align-items: center;
      min-height: 44px;
    }
  }
  .lado a:hover {
    color: var(--link);
  }
  .lado p {
    display: flex;
    flex-wrap: wrap;
    gap: 0 12px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  /* O que bate fica com fundo: os olhos comparam os dois lados sem ler tudo. */
  .igual {
    margin: 0 -4px;
    padding: 0 4px;
    border-radius: 5px;
    background: var(--suave);
    color: var(--cor-funda);
  }
  .mesmo {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--tinta-2);
    font-size: 12.5px;
    text-align: center;
  }
  .mesmo::before,
  .mesmo::after {
    content: '';
    flex: 1;
    height: 1px;
    background: var(--linha-forte);
  }
  .acoes {
    display: flex;
    gap: 6px;
  }
  h2 {
    margin-bottom: 10px;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .curta {
    display: none;
  }
  @media (max-width: 1100px) {
    .pares li {
      grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
      gap: 10px 18px;
    }
    .mesmo {
      order: -1;
      grid-column: 1 / -1;
      justify-self: start;
    }
    .mesmo::before,
    .mesmo::after {
      display: none;
    }
    .acoes {
      grid-column: 1 / -1;
    }
    .larga {
      display: none;
    }
    .curta {
      display: block;
    }
  }
  @media (max-width: 560px) {
    .pares li {
      grid-template-columns: minmax(0, 1fr);
    }
    .acoes .bt {
      flex: 1;
    }
  }
</style>
