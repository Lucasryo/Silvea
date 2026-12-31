<script lang="ts">
  import { onMount } from 'svelte';
  import { plural, semAcento } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Abas from '../pecas/novas/Abas.svelte';
  import Acha from '../pecas/novas/Acha.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { piorParte, tomDaSaude, type SaudeDaCasa } from './empresa';
  import Espera from '../pecas/novas/Espera.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';

  /** Cem pontos por clínica, com a conta aberta: cada parte diz quanto valeu, de quanto, e por quê. Nada de nota que ninguém sabe explicar. */
  const { onclinica }: { onclinica: (id: Id) => void } = $props();
  const f = new Fonte<{ itens: SaudeDaCasa[] }>(() => '/plataforma/saude-das-clinicas');
  onMount(() => void f.olha());
  let ordem = $state<'pontos' | 'caiu'>('pontos');
  let acha = $state('');
  let aberta = $state<Id | null>(null);
  const caiu = (x: SaudeDaCasa): number => (x.antes === null ? 0 : x.antes - x.pontos);
  const itens = $derived([...(f.v?.itens ?? [])].filter((x) => semAcento(x.clinica.nome).includes(semAcento(acha.trim()))).sort((a, b) => (ordem === 'caiu' ? caiu(b) - caiu(a) : 0) || a.pontos - b.pontos));
  const risco = $derived((f.v?.itens ?? []).filter((x) => x.pontos < 40).length);
  /** As que a tela pinta: o título não pode dizer que está tudo bem com seis números em cor de aviso logo abaixo. */
  const olhar = $derived((f.v?.itens ?? []).filter((x) => tomDaSaude(x.pontos)).length);
</script>

<Faixa><Abas nome="Saúde e uso" opcoes={[{ v: 'saude', t: 'Saúde' }, { v: 'uso', t: 'Uso' }]} valor="saude" onmuda={(x) => (location.hash = x)} naFaixa /><Acha nome="Procurar clínica" dica="Nome da clínica" bind:valor={acha} /><span class="cresce"></span><Segmento nome="Ordem" opcoes={[{ v: 'pontos', t: 'Menos pontos' }, { v: 'caiu', t: 'Mais caíram' }]} valor={ordem} onmuda={(o) => (ordem = o)} /></Faixa>
<div class="pagina-p">
  <Espera {f} n={8} />
  {#if f.v}
    <p class="abre">{risco ? `${plural(risco, 'clínica pede', 'clínicas pedem')} uma ligação esta semana.` : olhar ? `${plural(olhar, 'clínica perdeu', 'clínicas perderam')} pontos. Nenhuma em risco ainda.` : 'Nenhuma clínica em risco agora.'} <span class="apoio">Toque numa linha para ver a conta.</span></p>
    <ul>{#each itens as x (x.clinica.id)}{const p = $derived(piorParte(x))}{const vez = $derived(aberta === x.clinica.id)}
      <li class={{ vez }}>
        <button class="linha-s" aria-expanded={vez} onclick={() => (aberta = vez ? null : x.clinica.id)}>
          <b class={['pontos', tomDaSaude(x.pontos)]}>{x.pontos}</b>
          <span class="nome"><b>{x.clinica.nome}</b><small>{p ? p.porque : 'Nada tirou ponto'}</small></span>
          <span class="regua" role="img" aria-label="{x.pontos} de 100 pontos">{#each x.partes as q (q.nome)}<i style:flex-grow={q.de}><u style:--p={q.de ? q.pontos / q.de : 0} class={{ falta: p?.nome === q.nome }}></u></i>{/each}</span>
          <span class={['mudou', { ruim: caiu(x) >= 10 }]}>{caiu(x) > 0 ? `Caiu ${caiu(x)}` : caiu(x) < 0 ? `Subiu ${-caiu(x)}` : ''}</span>
        </button>
        {#if vez}<div class="conta surge"><table><tbody>{#each x.partes as q (q.nome)}<tr class={{ falta: q.pontos < q.de * 0.6 }}><th scope="row">{q.nome}</th><td class="num"><b>{q.pontos}</b> de {q.de}</td><td>{q.porque}</td></tr>{/each}</tbody><tfoot><tr><th scope="row">Soma</th><td class="num"><b>{x.pontos}</b> de 100</td><td>{x.antes === null ? 'Ainda sem mês para comparar' : `Há 30 dias eram ${x.antes}`}</td></tr></tfoot></table><button class="bt" onclick={() => onclinica(x.clinica.id)}>Abrir a ficha</button></div>{/if}
      </li>{/each}</ul>
  {/if}
</div>

<style>
  .abre {
    margin-bottom: 14px;
    font-size: 17px;
    font-weight: 600;
    letter-spacing: -0.015em;
  }
  .abre span {
    font-weight: 400;
    letter-spacing: 0;
  }
  ul {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  .linha-s {
    display: grid;
    grid-template-columns: 44px minmax(0, 1fr) minmax(160px, 34%) 76px;
    align-items: center;
    gap: 16px;
    width: 100%;
    min-height: 62px;
    padding: 8px 16px;
    transition: background-color 120ms;
  }
  .linha-s:hover,
  .vez .linha-s {
    background: var(--nevoa);
  }
  .linha-s:focus-visible {
    outline-offset: -2px;
  }
  .pontos {
    font-size: 21px;
    font-weight: 600;
    letter-spacing: -0.03em;
  }
  .pontos.atencao {
    color: var(--atencao);
  }
  .pontos.critico {
    color: var(--critico);
  }
  .nome b,
  small {
    display: block;
  }
  .nome b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  /* A largura de cada pedaço é o quanto a parte vale; o cheio é o quanto a clínica fez. */
  .regua {
    display: flex;
    gap: 2px;
    height: 10px;
  }
  .regua i {
    flex-basis: 0;
    border-radius: 3px;
    background: var(--linha);
    overflow: hidden;
  }
  .regua u {
    display: block;
    height: 100%;
    background: #a9aaad;
    transform: scaleX(var(--p));
    transform-origin: 0;
  }
  .regua .falta {
    background: var(--tinta-2);
  }
  .mudou {
    color: var(--tinta-2);
    font-size: 13px;
    text-align: right;
  }
  .ruim {
    color: var(--critico);
    font-weight: 600;
  }
  .conta {
    display: flex;
    align-items: flex-end;
    flex-wrap: wrap;
    gap: 14px;
    padding: 4px 16px 16px 76px;
    background: var(--nevoa);
  }
  table {
    flex: 1;
    border-spacing: 0;
  }
  th,
  td {
    padding: 7px 14px 7px 0;
    border-top: 1px solid var(--linha);
    font-weight: 400;
    text-align: left;
  }
  .num {
    width: 90px;
    white-space: nowrap;
  }
  tfoot :is(th, td) {
    border-top-color: var(--tinta);
    font-weight: 600;
  }
  .falta :is(.num b, td:last-child) {
    color: var(--atencao);
    font-weight: 600;
  }
  @media (max-width: 760px) {
    .linha-s {
      grid-template-columns: 38px minmax(0, 1fr) auto;
      gap: 8px 12px;
    }
    .regua {
      grid-area: 2 / 2 / 3 / 4;
    }
    .mudou {
      grid-area: 1 / 3;
    }
    .conta {
      padding-left: 16px;
    }
  }
</style>
