<script lang="ts">
  import { onMount } from 'svelte';
  import type { ClinicaDaPlataforma } from '../gestao/tipos';
  import { busca, le } from '../nucleo/api';
  import { alta } from '../nucleo/tempo';
  import type { Id } from '../nucleo/tipos';
  import { SITUACAO } from './dados';
  import { PRIORIDADES, type Chamado, type Prioridade } from './empresa';
  import { codigoDe, ha, type Registro } from './console';
  import { posso } from './posso.svelte';
  import { nomeDoTipo } from './tipos';

  /** O que a pessoa precisa saber para responder sem perguntar: quem é a clínica, em que plano está e o pedido que falhou, achado pelo código. */
  interface Props { c: Chamado; casa: ClinicaDaPlataforma | undefined; onclinica: (id: Id) => void; onmuda: (m: { prioridade: Prioridade }, disse: string, volta?: { prioridade: Prioridade }) => Promise<void> }
  const { c, casa, onclinica, onmuda }: Props = $props();
  let falhou = $state.raw<Registro | null | undefined>(undefined);
  onMount(() => {
    if (c.codigo) void le<{ itens: Registro[] }>(`/plataforma/registros${busca({ busca: c.codigo, periodo: '30d' })}`).then((r) => void (falhou = r.itens[0] ?? null), () => void (falhou = null));
  });
  const manda = $derived(posso('clientes', 'operacao'));
</script>

<aside aria-label="Contexto">
  <section><h3>Clínica</h3><button class="trecho nome" onclick={() => onclinica(c.clinica.id)}>{c.clinica.nome}</button>
    <dl>{#if casa}<dt>Plano</dt><dd>{casa.plano.nome}</dd><dt>Situação</dt><dd>{SITUACAO[casa.situacao].t}</dd><dt>Sistema</dt><dd>{nomeDoTipo(casa.areas.ids)}</dd>{#if casa.area}<dt>Especialidade</dt><dd>{casa.area}</dd>{/if}{/if}<dt>Quem escreveu</dt><dd>{c.quem}</dd>{#if c.tela}<dt>Tela</dt><dd>{alta(c.tela.replaceAll('-', ' '))}</dd>{/if}<dt>Aberto</dt><dd>{ha(c.criado_em)}</dd>{#if c.primeira_resposta_min !== null}<dt>Respondido em</dt><dd>{c.primeira_resposta_min < 60 ? `${c.primeira_resposta_min} min` : `${Math.round(c.primeira_resposta_min / 60)} h`}</dd>{/if}</dl></section>
  {#if c.codigo}<section><h3>O que falhou</h3>
    {#if falhou}<p class="rota">{falhou.metodo} {falhou.rota}</p><p class="apoio">Respondeu {falhou.status}, {ha(falhou.em)}</p>{:else if falhou === null}<p class="apoio">Nenhum registro guardado com este código.</p>{/if}
    <div class="linha quebra"><a class="bt" href="#registros/busca={c.codigo}&periodo=30d">Código {codigoDe(c.codigo)}</a>{#if c.erro_id}<a class="bt" href="#erros/{c.erro_id}">Ver o erro</a>{/if}</div></section>{/if}
  <section><h3>Prioridade</h3>{#if manda}<div class="lista" role="radiogroup" aria-label="Prioridade">{#each Object.entries(PRIORIDADES) as [k, t] (k)}<button role="radio" aria-checked={c.prioridade === k} onclick={() => c.prioridade === k || onmuda({ prioridade: k as Prioridade }, `Prioridade: ${t.toLowerCase()}.`, { prioridade: c.prioridade })}>{t}</button>{/each}</div>{:else}<p>{PRIORIDADES[c.prioridade]}</p>{/if}</section>
</aside>

<style>
  aside {
    padding: 18px 18px 30px;
    border-left: 1px solid var(--linha);
    background: var(--nevoa);
    overflow-y: auto;
  }
  section + section {
    margin-top: 20px;
    padding-top: 18px;
    border-top: 1px solid var(--linha);
  }
  h3 {
    margin-bottom: 8px;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 500;
  }
  .nome {
    font-size: 16px;
    font-weight: 600;
  }
  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 7px 14px;
    margin-top: 12px;
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    text-align: right;
    overflow-wrap: anywhere;
  }
  .rota {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .rota + .apoio {
    margin-bottom: 10px;
  }
  .lista {
    display: grid;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: #fff;
    overflow: hidden;
  }
  .lista button {
    min-height: 36px;
    padding: 4px 12px;
  }
  .lista button + button {
    border-top: 1px solid var(--linha);
  }
  .lista button:hover {
    background: var(--nevoa);
  }
  .lista [aria-checked='true'] {
    background: var(--suave);
    font-weight: 600;
  }
  @media (max-width: 1180px) {
    aside {
      grid-area: 1 / 2;
      display: flex;
      gap: 26px;
      max-height: 210px;
      padding: 14px 22px;
      border: 0;
      border-bottom: 1px solid var(--linha);
    }
    aside section {
      flex: 1;
    }
    section + section {
      margin: 0;
      padding: 0;
      border: 0;
    }
  }
  @media (max-width: 760px) {
    aside {
      display: block;
      max-height: none;
      margin: 0 0 60px;
      padding: 18px 16px;
      border-top: 1px solid var(--linha);
    }
    section + section {
      margin-top: 18px;
    }
  }
</style>
