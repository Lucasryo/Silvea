<script lang="ts">
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import type { Convenio, Curto, Regra } from '../dinheiro/tipos';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio } from '../nucleo/tempo';
  import type { Centavos, Procedimento } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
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
  <div class="grupos">
    {#each grupos as g, i (g.q.id)}
      <section class="cartao sobe" style:--i={i}>
        <div class="linha larga"><h2>{g.q.nome}</h2><button class="bt solto so" aria-label="Nova regra para {g.q.curto}" onclick={(e) => onnova(g.q.id, origemDe(e))}><Icone nome="mais" /></button></div>
        <ul>
          {#each g.v as r (r.id)}
            <li class={{ ganha: ganha?.id === r.id }}><span class="cresce"><b>{nome(r)}</b><small>{ganha?.id === r.id ? 'vale para o atendimento simulado' : r.ate ? `acaba em ${diaCheio(r.ate)}` : `desde ${diaCheio(r.de)}`}</small></span><b class="v">{emPalavras(r)}</b>
              {#if !r.ate}<button class="bt solto so" aria-label="Encerrar: {nome(r)}" onclick={(e) => onencerra(r, origemDe(e))}><Icone nome="x" t={16} /></button>{:else}<span class="vao"></span>{/if}</li>
          {:else}<li class="apoio">Nenhuma regra. Os atendimentos ficam sem repasse até alguém criar.</li>{/each}
        </ul>
      </section>
    {/each}
  </div>
  <section class="teste cartao sobe" style:--i={3} aria-label="Testar um atendimento">
    <h2>E se fosse este atendimento?</h2>
    <p class="apoio">Só simula, não grava nada.</p>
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
  </section>
</div>

<style>
  .regras {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 360px;
    align-items: start;
    gap: 24px;
  }
  .grupos {
    display: grid;
    gap: 16px;
  }
  section {
    padding: 14px 18px 12px;
  }
  h2 {
    font-size: 15px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 50px;
    margin-inline: -10px;
    padding: 4px 0 4px 10px;
    border-radius: var(--r);
    transition: background-color 220ms;
  }
  .ganha {
    background: var(--suave);
  }
  .ganha .v {
    color: var(--link);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .v {
    text-align: right;
  }
  .vao {
    width: var(--alvo);
  }
  .teste {
    position: sticky;
    top: 24px;
    display: grid;
    gap: 14px;
    padding: 18px;
  }
  .teste h2 + p {
    margin-top: -12px;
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
    background: color-mix(in srgb, var(--cor) 17%, #fff);
    overflow: hidden;
  }
  i {
    display: block;
    height: 100%;
    background: var(--cor);
    transform-origin: bottom;
    transition: transform 520ms var(--curva);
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
