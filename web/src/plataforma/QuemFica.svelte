<script lang="ts">
  import { reais } from '../nucleo/dinheiro';
  import { plural } from '../nucleo/texto';
  import { deCem, mesAno, mesCurto, type Financeiro } from './empresa';

  /** Quem continua pagando depois de um ano, por mês de entrada, e em que plano está. */
  const { v }: { v: Financeiro } = $props();
  const r = $derived(v.retencao);
  const colunas = $derived(Math.max(0, ...v.turmas.map((t) => t.ficaram.length)));
  const total = $derived(Math.max(1, v.planos.reduce((t, p) => t + p.valor, 0)));
  const TONS = ['#6c6e72', '#a9aaad', '#c9cacb', '#dcdcd9', '#ececea'];
</script>

<section>
  {#if r.bruta !== null}<h2>De cada R$ 100 que pagavam há um ano, {reais(deCem(r.bruta) * 100)} continuam.</h2>
    <p class="diz">{#if r.liquida !== null}Contando quem cresceu no caminho, viram {reais(deCem(r.liquida) * 100)}: {r.liquida >= 10_000 ? 'as que ficaram cobrem as que saíram.' : 'as que ficaram ainda não cobrem as que saíram.'}{/if}{#if r.clinicas !== null}{' '}Em número de clínicas, ficaram {deCem(r.clinicas)} de cada 100.{/if}</p>
  {:else}<h2>Ainda não dá para dizer quem fica.</h2><p class="diz">A conta compara com um ano atrás, e a primeira clínica ainda não completou um ano pagando.</p>{/if}
</section>
<section><h3>Por mês de entrada</h3><p class="apoio">Quantas clínicas de cada mês continuam pagando, mês depois de mês.</p>
  {#if v.turmas.length}<div class="rola"><table><thead><tr><th scope="col">Entraram em</th>{#each { length: colunas } as _, k (k)}<th scope="col">{k ? (k === 1 ? '1 mês' : k) : 'No mês'}</th>{/each}</tr></thead><tbody>{#each v.turmas as t (t.mes)}<tr><th scope="row"><b>{mesCurto(t.mes)} {t.mes.slice(2, 4)}</b><small>{plural(t.entraram, 'clínica', 'clínicas')}</small></th>{#each { length: colunas } as _, k (k)}{const n = $derived(t.ficaram[k])}<td>{#if n !== undefined}<span class={{ menos: n < (t.ficaram[k - 1] ?? n) }} style:--p={t.entraram ? n / t.entraram : 0} title="{mesAno(t.mes)}, {k ? `${plural(k, 'mês', 'meses')} depois` : 'no mês em que entraram'}: {n} de {t.entraram}">{n}</span>{/if}</td>{/each}</tr>{/each}</tbody></table></div>
    <p class="miudo">Quanto mais clara a casa, menos gente ficou. O traço embaixo marca o mês em que alguém saiu.</p>
  {:else}<p class="apoio">A primeira turma aparece no mês em que uma clínica começar a pagar.</p>{/if}
</section>
<section><h3>De qual plano vem a receita</h3>
  <div class="tira" aria-hidden="true">{#each v.planos as p, i (p.plano)}<i style:flex-grow={p.valor / total} style:background={TONS[Math.min(i, TONS.length - 1)]}></i>{/each}</div>
  <ul>{#each v.planos as p, i (p.plano)}<li><i style:background={TONS[Math.min(i, TONS.length - 1)]}></i><span class="cresce">{p.plano}</span><span class="apoio">{plural(p.clinicas, 'clínica', 'clínicas')}</span><b>{reais(p.valor)}</b><span class="fatia">{Math.round((p.valor / total) * 100)}%</span></li>{/each}</ul>
</section>

<style>
  h2 {
    max-width: 30ch;
    font-size: clamp(24px, 2.8vw, 34px);
    font-weight: 600;
    letter-spacing: -0.032em;
    line-height: 1.16;
  }
  .diz {
    max-width: 70ch;
    margin-top: 12px;
    font-size: 16px;
    line-height: 1.6;
  }
  h3 {
    font-size: 14px;
    font-weight: 600;
  }
  .rola {
    margin: 12px 0 8px;
  }
  table {
    border-spacing: 2px;
  }
  thead th {
    padding: 0 0 4px;
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 500;
    white-space: nowrap;
  }
  th[scope='row'] {
    padding-right: 18px;
    font-weight: 400;
    text-align: left;
    white-space: nowrap;
  }
  thead th:first-child {
    text-align: left;
  }
  th b {
    display: inline-block;
    width: 54px;
    font-weight: 600;
  }
  th small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  td {
    padding: 0;
  }
  td span {
    position: relative;
    display: grid;
    place-items: center;
    width: 58px;
    height: 34px;
    border-radius: 5px;
    /* Uma cor só, do claro ao escuro, sempre com a letra em tinta por cima. */
    background: color-mix(in srgb, #45474b calc(8% + var(--p) * 30%), #fff);
    font-weight: 600;
  }
  .menos::after {
    content: '';
    position: absolute;
    inset: auto 10px 4px;
    height: 2px;
    border-radius: 2px;
    background: var(--atencao);
  }
  .tira {
    display: flex;
    gap: 2px;
    height: 16px;
    margin: 12px 0 6px;
    border-radius: 5px;
    overflow: hidden;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 44px;
    border-bottom: 1px solid var(--linha);
  }
  li i {
    width: 10px;
    height: 10px;
    border-radius: 3px;
  }
  li b {
    min-width: 84px;
    font-weight: 600;
    text-align: right;
  }
  .fatia {
    width: 42px;
    color: var(--tinta-2);
    text-align: right;
  }
  ul {
    max-width: 640px;
  }
  @media (max-width: 360px) {
    li {
      gap: 8px;
    }
    li b {
      min-width: 0;
    }
    .fatia {
      width: 34px;
    }
  }
</style>
