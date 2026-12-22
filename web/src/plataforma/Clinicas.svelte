<script lang="ts">
  import { flip } from 'svelte/animate';
  import type { ClinicaDaPlataforma, Plano, SituacaoClinica } from '../gestao/tipos';
  import { recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { semAcento } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Vazio from '../pecas/Vazio.svelte';
  import { muda, noticia, PASSOS, SITUACAO, uso, type Mudanca, type Somas } from './dados';
  import PopClinica from './PopClinica.svelte';
  import PopNova from './PopNova.svelte';

  interface Props { casas: ClinicaDaPlataforma[]; somas: Somas; planos: Plano[]; mais: (() => Promise<void>) | null; onmudou: (c: ClinicaDaPlataforma) => void; onvelha: () => void }
  const { casas, somas, planos, mais, onmudou, onvelha }: Props = $props();
  const agora = Date.now();
  let so = $state<SituacaoClinica | null>(null);
  let busca = $state('');
  let pop = $state.raw<{ q: 'nova'; de: Origem } | { q: 'uma'; id: Id; de: Origem } | null>(null);
  const diz = $derived(noticia(somas, casas));
  const total = $derived(Object.values(somas).reduce((a, b) => a + b, 0));
  const ORDEM = Object.keys(SITUACAO) as SituacaoClinica[];
  // Quem precisa de você vem primeiro; quem parou de usar logo depois.
  const peso = (c: ClinicaDaPlataforma): number => ORDEM.indexOf(c.situacao) * 2 - (uso(c, agora).parada ? 3 : 0);
  const vistas = $derived(casas.filter((c) => (!so || c.situacao === so) && semAcento(`${c.nome} ${c.slug} ${c.responsavel} ${c.area ?? ''}`).includes(semAcento(busca.trim()))).sort((a, b) => peso(a) - peso(b) || a.nome.localeCompare(b.nome, 'pt-BR')));
  const aberta = $derived(pop?.q === 'uma' ? casas.find((c) => c.id === (pop as { id: Id }).id) : undefined);
  const ate = (c: ClinicaDaPlataforma): number | null => planos.find((p) => p.id === c.plano.id)?.usuarios_ate ?? null;

  /** Toda mudança tem volta: o que estava antes fica no Desfazer. */
  async function faz(c: ClinicaDaPlataforma, m: Mudanca, texto: string, volta: Mudanca): Promise<boolean> {
    try {
      const n = await muda(c, m);
      onmudou(n);
      if (m.situacao === 'ativa' && c.situacao === 'implantacao') festa.mostra(`${c.nome} está no ar`, 'Os cinco passos terminaram.');
      avisos.mostra(texto, () => void muda(n, volta).then(onmudou, (e: unknown) => avisos.ruim(recado(e))));
      return true;
    } catch (e) {
      avisos.ruim(recado(e));
      onvelha();
      return false;
    }
  }
  const passo = (c: ClinicaDaPlataforma): Promise<boolean> =>
    c.passo < 5 ? faz(c, { passo: c.passo + 1 }, `${PASSOS[c.passo - 1]}: pronto.`, { passo: c.passo }) : faz(c, { situacao: 'ativa' }, `${c.nome} está ativa.`, { situacao: 'implantacao' });
</script>

<header class="linha quebra larga"><div><h1>{diz.titulo}</h1><p class="apoio">{diz.sub}</p></div><button class="bt tinta" onclick={(e) => (pop = { q: 'nova', de: origemDe(e) })}><Icone nome="mais" t={18} />Criar clínica</button></header>
{#if total}
  <div class="filtros"><div class="linha rola" role="group" aria-label="Situação"><button class="pilula" aria-pressed={!so} onclick={() => (so = null)}>Todas {total}</button>{#each ORDEM.filter((k) => somas[k]) as k (k)}<button class="pilula" aria-pressed={so === k} onclick={() => (so = so === k ? null : k)}>{SITUACAO[k].t} {somas[k]}</button>{/each}</div>
    <label class="acha"><Icone nome="busca" t={18} /><input type="search" placeholder="Clínica ou pessoa" aria-label="Buscar clínica ou pessoa" bind:value={busca} /></label></div>
  <ul>
    {#each vistas as c, i (c.id)}
      {const u = $derived(uso(c, agora))}{const cabe = $derived(ate(c))}
      <li class="sobe" style:--i={Math.min(i, 8)} animate:flip={{ duration: 320 }}>
        <button class="casa" onclick={(e) => (pop = { q: 'uma', id: c.id, de: origemDe(e) })}>
          <span class="selo" style:background={c.cor} aria-hidden="true">{c.nome[0]}</span>
          <span class="nome"><b class="corta">{c.nome}</b><small class="corta">{c.area ?? c.endereco}</small></span>
          <span class="sit"><em class={['etiqueta', SITUACAO[c.situacao].tom]}>{SITUACAO[c.situacao].t}</em>
            {#if c.situacao === 'implantacao'}<span class="gotas" aria-hidden="true">{#each PASSOS as _, k (k)}<i class={{ cheia: k < c.passo - 1, vez: k === c.passo - 1 }}></i>{/each}</span><small>Passo {c.passo} de 5: {PASSOS[c.passo - 1]!.toLowerCase()}</small>
            {:else}<small class={{ alerta: u.parada }}>{c.aviso ?? u.t}</small>{/if}</span>
          <span class="uso"><b>{c.plano.nome}</b><small class={{ alerta: cabe !== null && c.usuarios >= cabe }}>{c.usuarios}{cabe === null ? '' : ` de ${cabe}`} pessoas</small></span>
          <span class="resp"><small>Responsável</small>{c.responsavel}</span>
        </button>
        {#if c.situacao === 'implantacao'}<button class="bt" onclick={() => passo(c)}>{c.passo < 5 ? 'Passo pronto' : 'Pôr no ar'}</button>{:else}<span class="dir" aria-hidden="true"><Icone nome="dir" t={18} /></span>{/if}
      </li>
    {:else}<li class="nada apoio">Nenhuma clínica com isso. {#if so || busca}<button class="bt link" onclick={() => { so = null; busca = ''; }}>Ver todas</button>{/if}</li>{/each}
  </ul>
  {#if mais}<button class="bt todo" onclick={mais}>Ver mais clínicas</button>{/if}
{:else}<Vazio titulo="A primeira clínica começa aqui" texto="Nome, endereço e quem responde por ela. O resto nasce pronto." />{/if}

{#if pop?.q === 'nova'}<PopNova {planos} de={pop.de} onfecha={() => (pop = null)} {onmudou} />
{:else if pop && aberta}<PopClinica c={aberta} {planos} de={pop.de} onfecha={() => (pop = null)} {faz} {passo} />{/if}

<style>
  header {
    align-items: flex-start;
    margin-bottom: 26px;
  }
  h1 {
    font-size: clamp(27px, 3.2vw, 40px);
    letter-spacing: -0.035em;
    text-wrap: balance;
  }
  .filtros {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 12px;
  }
  .acha {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 260px;
    border-bottom: 1px solid var(--linha-forte);
    color: var(--tinta-2);
  }
  .acha:focus-within {
    border-color: var(--tinta);
  }
  .acha input {
    flex: 1;
    min-width: 0;
    height: var(--alvo);
    border: 0;
    outline: 0;
    background: none;
    color: var(--tinta);
  }
  li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 136px;
    align-items: center;
    gap: 8px;
    border-bottom: 1px solid var(--linha);
  }
  .casa {
    display: grid;
    grid-template-columns: 44px minmax(0, 1.2fr) minmax(0, 1.5fr) minmax(0, 0.8fr) minmax(0, 1fr);
    align-items: center;
    gap: 18px;
    min-height: 88px;
    margin-left: -12px;
    padding: 10px 12px;
    border-radius: var(--r-g);
    text-align: left;
  }
  .casa:hover {
    background: var(--nevoa);
  }
  .casa > span {
    min-width: 0;
  }
  .selo {
    display: grid;
    place-items: center;
    width: var(--alvo);
    height: var(--alvo);
    border-radius: 50%;
    color: #fff;
    font-size: 16px;
    font-weight: 600;
  }
  b {
    display: block;
    font-weight: 600;
  }
  .nome b {
    font-size: 15px;
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  small.alerta {
    color: var(--atencao);
    font-weight: 600;
  }
  em {
    font-style: normal;
  }
  .sit {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 5px 10px;
  }
  .sit small {
    flex-basis: 100%;
  }
  .gotas {
    display: flex;
    gap: 5px;
  }
  .gotas i {
    width: 11px;
    height: 11px;
    border: 1.5px solid var(--linha-forte);
    border-radius: 0 50% 50% 50%;
    transform: rotate(45deg);
    transition: background-color 400ms, border-color 400ms;
  }
  .gotas .cheia {
    border-color: var(--ambar);
    background: var(--ambar);
  }
  .gotas .vez {
    border-color: var(--ambar);
  }
  li > .bt {
    padding-inline: 14px;
    white-space: nowrap;
  }
  .dir {
    justify-self: end;
    margin-right: 12px;
    color: var(--tinta-3);
  }
  .nada {
    display: block;
    padding: 24px 0;
  }
  @media (max-width: 1100px) {
    .casa {
      grid-template-columns: 44px minmax(0, 1fr) minmax(0, 1.2fr);
    }
    .uso,
    .resp {
      display: none;
    }
  }
  @media (max-width: 620px) {
    li {
      grid-template-columns: minmax(0, 1fr) auto;
      padding: 6px 0 10px;
    }
    .casa {
      grid-template-columns: 44px minmax(0, 1fr);
      gap: 8px 14px;
    }
    .sit {
      grid-column: 2;
    }
    .acha {
      width: 100%;
    }
  }
</style>
