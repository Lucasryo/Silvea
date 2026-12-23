<script lang="ts">
  import { rota } from '../../nucleo/rota.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCheio, diaCurto, partes } from '../../nucleo/tempo';
  import Icone from '../../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import Faixa from '../../pecas/novas/Faixa.svelte';
  import Cita from '../../vigilancia/Cita.svelte';
  import { DIZ, mudou, pct, porItem, type Choque, type Respostas } from './regra';
  import type { Visita } from './tipos';

  /** A visita fechada: o que saiu no relatório, parte por parte, e o papel a um toque. */
  const { v, antes, sobras }: { v: Visita; antes: Respostas | null; sobras: Choque[] } = $props();
  let papel = $state.raw<Origem | null>(null);
  const r = $derived(porItem(v.respostas));
  const pend = $derived(new Map(v.pendencias.filter((p) => p.visita_id === v.id).map((p) => [p.item_id, p])));
  const texto = $derived(new Map(v.roteiro.grupos.flatMap((g) => g.itens.map((i) => [i.id, i.texto] as const))));
</script>

<Faixa>
  <button class="bt solto volta" onclick={() => rota.vai(`/empresas/${v.empresa.id}`)}><Icone nome="esq" />{v.empresa.nome}</button>
  <span class="cresce"></span>
  <button class="bt tinta" onclick={(e) => (papel = origemDe(e))}>Ver o papel</button>
</Faixa>
<div class="pagina folha">
  {#if sobras.length}
    <section class="sobra" role="alert"><h2>A visita fechou em outro aparelho</h2><p>Isto estava neste aparelho e não entrou no relatório. Se fizer falta, anote na empresa.</p><ul>{#each sobras as s (s.item)}<li><b>{texto.get(s.item)}</b> {[DIZ[s.meu!.vale], s.meu!.nota, s.meu!.quem].filter(Boolean).join(', ')}</li>{/each}</ul></section>
  {/if}
  <header>
    <div class="cresce"><h1>Visita de {diaCheio(v.dia)}</h1><p class="apoio">{v.roteiro.nome}. Assinada por {v.por.nome}{v.por.conselho ? `, ${v.por.conselho}` : ''}{v.fechada_em ? `, em ${diaCurto(partes(v.fechada_em, sessao.fuso).dia)}` : ''}.</p><p><Cita norma={v.roteiro.norma} /></p></div>
    <p class="nota"><b>{v.conta.conforme_pct === null ? 'Sem conta' : pct(v.conta.conforme_pct)}</b><small>{#if v.conta.conforme_pct !== null}certo{#if v.anterior && v.anterior.conforme_pct !== null}. Era {pct(v.anterior.conforme_pct)} em {diaCurto(v.anterior.dia)}{/if}{/if}</small></p>
  </header>
  {#if v.conta.sem_resposta}<p class="fora">{v.conta.sem_resposta === 1 ? 'Um item não foi visto e ficou' : `${v.conta.sem_resposta} dos ${texto.size} itens não foram vistos e ficaram`} fora da conta.</p>{/if}
  {#if v.texto}<p class="texto">{v.texto}</p>{/if}
  {#each v.roteiro.grupos as g, n (g.id)}
    {const s = $derived(v.conta.por_grupo.find((y) => y.id === g.id))}
    {const ordem = $derived([...g.itens].sort((a, b) => Number(r[b.id]?.vale === 'nao') - Number(r[a.id]?.vale === 'nao')))}
    <details class="sobe" style:--i={n} open={Boolean(s?.nao)}>
      <summary><span class="cresce"><b>{g.nome}</b></span>{#if s}{#if s.nao}<span class="etiqueta atencao">{s.nao} a acertar</span>{/if}<span class="fio" aria-hidden="true"><i style:width="{s.conforme_pct ?? 0}%"></i></span><span class="pct">{s.conforme_pct === null ? (s.sem_resposta ? 'não vista' : 'não se aplica') : pct(s.conforme_pct)}</span>{/if}</summary>
      <ul>
        {#each ordem as i (i.id)}
          {const y = $derived(r[i.id])}
          {const m = $derived(antes && mudou(antes, r, i.id))}
          <li><span class="cresce">{i.texto}{#if y?.nota}<small class="viu">{y.nota}</small>{/if}{#if y?.vale === 'nao'}<small>{y.quem}, até {diaCurto(y.ate!)}{pend.get(i.id)?.situacao === 'resolvida' ? '. Já acertado' : ''}</small>{/if}</span><span class={['diz', y?.vale]}>{y ? DIZ[y.vale] : 'Sem resposta'}{#if m}<small>{m}</small>{/if}</span></li>
        {/each}
      </ul>
    </details>
  {/each}
</div>
{#if papel}{#await import('../../papel/VerPapel.svelte') then { default: VerPapel }}<VerPapel titulo="Relatório da visita" sub={v.empresa.nome} folhas={[{ nome: 'Relatório', caminho: `/visitas-tecnicas/${v.id}/papel` }]} de={papel ?? undefined} onfecha={() => (papel = null)} />{/await}{/if}

<style>
  .volta {
    justify-content: flex-start;
    margin-left: -12px;
    padding-left: 6px;
  }
  .folha {
    max-width: 920px;
    margin-inline: auto;
  }
  header {
    display: flex;
    align-items: flex-start;
    gap: 24px;
    margin-bottom: 18px;
  }
  .nota {
    text-align: right;
  }
  .nota b {
    display: block;
    font-size: 34px;
    font-weight: 650;
    letter-spacing: -0.03em;
    line-height: 1.1;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .fora {
    margin-bottom: 14px;
    font-weight: 550;
  }
  .texto {
    margin-bottom: 18px;
    white-space: pre-wrap;
  }
  details {
    border-top: 1px solid var(--linha);
  }
  summary {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 48px;
    cursor: pointer;
  }
  summary b {
    font-weight: 600;
  }
  .fio {
    flex: none;
    width: 90px;
    height: 4px;
    border-radius: 2px;
    background: var(--linha-forte);
    overflow: hidden;
  }
  .fio i {
    display: block;
    height: 100%;
    background: var(--feito);
  }
  .pct {
    flex: none;
    width: 92px;
    color: var(--tinta-2);
    text-align: right;
  }
  li {
    display: flex;
    align-items: flex-start;
    gap: 16px;
    padding: 10px 0;
    border-top: 1px solid var(--linha);
    color: var(--tinta-2);
  }
  li .viu {
    color: var(--tinta);
    font-size: 14px;
  }
  .diz {
    flex: none;
    text-align: right;
  }
  .diz.nao {
    color: var(--atencao);
    font-weight: 600;
  }
  .sobra {
    margin-bottom: 18px;
    padding: 14px 16px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  .sobra li {
    display: block;
    padding: 4px 0;
    border: 0;
    color: var(--tinta);
  }
  @media (max-width: 760px) {
    header {
      display: grid;
      gap: 10px;
    }
    .nota {
      display: flex;
      align-items: baseline;
      gap: 8px;
      text-align: left;
    }
    .fio {
      display: none;
    }
    .pct {
      width: auto;
    }
  }
</style>
