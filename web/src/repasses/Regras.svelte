<script lang="ts">
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import type { Convenio, Curto, Regra } from '../dinheiro/tipos';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, diaCurto } from '../nucleo/tempo';
  import type { Centavos, Procedimento } from '../nucleo/tipos';
  import { pasta } from '../agenda/pasta';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import { acha, emPalavras, peso, rende } from './conta';
  /** As regras de cada pessoa, da mais específica ao resto, e um atendimento de mentira para ver qual delas ganha. */
  interface Props { quem: Curto[]; regras: Regra[]; procs: Procedimento[]; convs: Convenio[]; nome: (r: Regra) => string; onnova: (quem: string, de: Origem) => void; onencerra: (r: Regra, de: Origem) => void }
  const { quem, regras, procs, convs, nome, onnova, onencerra }: Props = $props();
  const grupos = $derived(quem.map((q) => ({ q, v: regras.filter((r) => r.profissional_id === q.id).sort((a, b) => peso(b) - peso(a) || nome(a).localeCompare(nome(b), 'pt-BR')) })));
  /* svelte-ignore state_referenced_locally */
  let prof = $state(quem[0]?.id ?? '');
  let proc = $state('');
  let conv = $state('');
  let valor = $state<Centavos | null>(null);
  const oque = $derived(proc || procs[0]?.id || '');
  const preco = $derived(valor ?? procs.find((p) => p.id === oque)?.preco ?? 0);
  const ganha = $derived(acha(regras, { profissional_id: prof, procedimento_id: oque, convenio_id: conv || null, dia: sessao.hoje }));
  const vem = $derived(ganha ? rende(ganha, preco) : 0);
</script>

<div class="regras">
  <div class="lista">
    <Tabela nome="Regras de repasse" vez={regras}>
      {#snippet alto()}<th>Quando vale</th><th class="larga">Vale desde</th><th class="num">Recebe</th><th class="acao"><span class="so-leitor">Ação</span></th>{/snippet}
      {#snippet linhas()}
        {#each grupos as g (g.q.id)}
          <tr class="pessoa"><th colspan="4" scope="rowgroup"><span class="linha"><i style:background={pasta(g.q.id)}></i><b class="cresce">{g.q.nome}</b><button class="bt solto" aria-label="Nova regra para {g.q.curto}" onclick={(e) => onnova(g.q.id, origemDe(e))}>Regra</button></span></th></tr>
          {#each g.v as r (r.id)}
            <tr data-id={r.id} class={{ ganha: ganha?.id === r.id }}>
              <td class="um"><span class="nome">{nome(r)}{#if ganha?.id === r.id}<em class="etiqueta cor">vale na simulação</em>{/if}</span></td>
              <td class="larga apagado">{diaCheio(r.de)}{r.ate ? ` até ${diaCheio(r.ate)}` : ''}</td>
              <td class="tres apagado celular">{r.ate ? `acaba em ${diaCheio(r.ate)}` : `desde ${diaCheio(r.de)}`}</td>
              <td class="num dois">{emPalavras(r)}</td>
              <td class="acao quatro">{#if !r.ate}<button class="bt solto" aria-label="Encerrar: {nome(r)}" onclick={(e) => onencerra(r, origemDe(e))}>Encerrar</button>{:else}<span class="etiqueta">Acaba {diaCurto(r.ate)}</span>{/if}</td>
            </tr>
          {:else}<tr><td colspan="4" class="um apagado vazio">Nenhuma regra. Os atendimentos ficam sem repasse até alguém criar.</td></tr>{/each}
        {/each}
      {/snippet}
    </Tabela>
    <p class="miudo">A regra mais específica ganha: primeiro o procedimento, depois quem paga.</p>
  </div>
  <section class="teste bandeja" aria-label="Testar um atendimento">
    <header><h2 class="cresce">E se fosse este atendimento?</h2><span>Só simula</span></header>
    <div class="miolo">
    <label class="campo"><span>Quem atende</span><select class="entrada" bind:value={prof}>{#each quem as q (q.id)}<option value={q.id}>{q.nome}</option>{/each}</select></label>
    <label class="campo"><span>O quê</span><select class="entrada" value={oque} onchange={(e) => { proc = e.currentTarget.value; valor = null; }}>{#each procs as p (p.id)}<option value={p.id}>{p.nome}</option>{/each}</select></label>
    <label class="campo"><span>Quem paga</span><select class="entrada" bind:value={conv}><option value="">Particular</option>{#each convs as c (c.id)}<option value={c.id}>{c.nome}</option>{/each}</select></label>
    <CampoReais rotulo="Valor, já sem descontos" valor={preco} onmuda={(v) => (valor = v)} />
    <div class="sai" aria-live="polite">
      {#if ganha}
        <div class="vaso" aria-hidden="true"><i style:transform="scaleY({preco ? Math.min(1, vem / preco) : 0})"></i></div>
        <div><span>Repasse</span><strong>{reais(vem)}</strong><small>{nome(ganha)}: {emPalavras(ganha)}. {vem > preco ? `A clínica completa ${reais(vem - preco)}` : `Ficam ${reais(preco - vem)} na clínica`}.</small></div>
      {:else}<div><strong>Sem regra</strong><small>Este atendimento não teria repasse, e o mês não fecharia.</small></div>{/if}
    </div>
    </div>
  </section>
</div>

<style>
  .regras {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 330px;
    align-items: start;
    gap: 16px;
  }
  .lista {
    display: grid;
    gap: 10px;
    min-width: 0;
  }
  h2 {
    color: var(--tinta);
    font-size: 14px;
  }
  .pessoa th {
    height: 42px;
    padding: 2px 8px 2px 12px;
    background: var(--papel);
    color: var(--tinta);
    font-size: 14px;
  }
  .pessoa b {
    white-space: normal;
  }
  .pessoa i {
    flex: none;
    width: 4px;
    height: 16px;
    border-radius: 2px;
  }
  .pessoa:hover th {
    background: var(--papel);
  }

  .nome {
    font-weight: 500;
  }
  td.um.vazio {
    white-space: normal;
  }
  em {
    margin-left: 8px;
    font-style: normal;
  }
  tr {
    transition: background-color 220ms;
  }
  .ganha {
    background: var(--suave);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .teste {
    position: sticky;
    top: 16px;
  }
  .miolo {
    display: grid;
    gap: 12px;
  }
  .sai {
    display: flex;
    align-items: center;
    gap: 16px;
    min-height: 104px;
    padding: 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  strong {
    display: block;
    font-size: 22px;
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.2;
  }
  .vaso {
    flex: none;
    width: 34px;
    height: 76px;
    border-radius: var(--r);
    background: color-mix(in srgb, var(--cor) 17%, var(--papel));
    overflow: hidden;
  }
  .vaso i {
    display: block;
    height: 100%;
    background: var(--cor);
    transform-origin: bottom;
    transition: transform 520ms var(--curva);
  }
  @media (min-width: 761px) {
    .celular {
      display: none;
    }
    td.um {
      padding-left: 26px;
    }
  }
  @media (max-width: 760px) {
    em {
      display: none;
    }
    .pessoa th {
      display: block;
      grid-column: 1 / -1;
      height: auto;
      border: 0;
      padding-right: 0;
    }
  }
  @media (max-width: 1000px) {
    .regras {
      grid-template-columns: minmax(0, 1fr);
    }
    .teste {
      position: static;
    }
  }
</style>
