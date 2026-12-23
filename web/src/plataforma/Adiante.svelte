<script lang="ts">
  import { reais } from '../nucleo/dinheiro';
  import { alta } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import { nomeMes, type FaixaAtraso, type Financeiro } from './empresa';

  /** O que atrasou, por há quanto tempo, e o que deve entrar nos próximos meses, com a conta escrita ao lado. */
  const { v }: { v: Financeiro } = $props();
  const FAIXAS: Record<FaixaAtraso, { t: string; faz: string }> = {
    '1a7': { t: 'De 1 a 7 dias', faz: 'Quase sempre é esquecimento. Um lembrete resolve.' },
    '8a30': { t: 'De 8 a 30 dias', faz: 'Vale uma ligação para quem responde pela clínica.' },
    '31a60': { t: 'De 31 a 60 dias', faz: 'Combine uma data e anote na ficha.' },
    mais: { t: 'Mais de 60 dias', faz: 'Hora de decidir: um acordo ou suspender.' },
  };
  const tarde = $derived(v.atraso.reduce((t, a) => t + a.valor, 0));
  const maior = $derived(Math.max(1, ...v.atraso.map((a) => a.valor)));
  const topo = $derived(Math.max(1, v.hoje.recorrente, ...v.previsao.map((p) => Math.max(p.certo, p.provavel))));
</script>

<section>
  <h2>{tarde ? `${reais(tarde)} atrasados, de ${plural(v.atraso.reduce((t, a) => t + a.clinicas, 0), 'clínica', 'clínicas')}.` : 'Ninguém está atrasado.'}</h2>
  {#if tarde}<ul class="faixas">{#each v.atraso as a (a.faixa)}{const f = $derived(FAIXAS[a.faixa])}<li class={{ nada: !a.valor }}><span class="nome">{f.t}</span><span class="barra"><i class={{ grave: a.faixa === '31a60' || a.faixa === 'mais' }} style:--p={a.valor / maior}></i></span><b>{a.valor ? reais(a.valor) : 'Nada'}</b><span class="apoio faz">{a.valor ? `${plural(a.clinicas, 'clínica', 'clínicas')}. ${f.faz}` : ''}</span></li>{/each}</ul>
    <a class="bt" href="#cobranca">Ver quem são</a>{/if}
</section>
<section><h3>O que deve entrar</h3><p class="apoio">Cheio é o que já está combinado. Riscado é o quanto isso pode mudar, se os próximos meses andarem como os últimos.</p>
  <ol class="previsao">
    <li><span class="nome">Hoje</span><span class="barra alta"><i class="hoje" style:--p={v.hoje.recorrente / topo}></i></span><span class="num"><b>{reais(v.hoje.recorrente)}</b></span><span class="apoio">O que as clínicas ativas pagam por mês agora.</span></li>
    {#each v.previsao as p (p.mes)}<li><span class="nome">{alta(nomeMes(p.mes))}</span><span class="barra alta"><i style:--p={Math.min(p.certo, p.provavel) / topo}></i>{#if p.provavel !== p.certo}<i class="talvez" style:--p={Math.abs(p.provavel - p.certo) / topo} style:--de={Math.min(p.certo, p.provavel) / topo}></i>{/if}</span><span class="num"><b>{reais(p.certo)}</b>{#if p.provavel !== p.certo}<small>pode {p.provavel > p.certo ? 'chegar' : 'cair'} a {reais(p.provavel)}</small>{/if}</span><span class="apoio">{p.conta}</span></li>{/each}
  </ol>
</section>

<style>
  h2 {
    font-size: clamp(24px, 2.8vw, 34px);
    font-weight: 600;
    letter-spacing: -0.032em;
    line-height: 1.16;
  }
  h3 {
    font-size: 14px;
    font-weight: 600;
  }
  ul,
  ol {
    margin: 14px 0;
    border-top: 1px solid var(--linha);
  }
  li {
    display: grid;
    grid-template-columns: 130px minmax(90px, 1fr) 110px minmax(0, 1.3fr);
    align-items: center;
    gap: 4px 18px;
    min-height: 58px;
    padding: 10px 0;
    border-bottom: 1px solid var(--linha);
  }
  .nada {
    color: var(--tinta-3);
  }
  .nada b {
    font-weight: 400;
  }
  .nome {
    font-weight: 550;
  }
  .barra {
    position: relative;
    height: 10px;
    border-radius: 3px;
    background: var(--bandeja);
    overflow: hidden;
  }
  .alta {
    height: 22px;
    border-radius: 5px;
  }
  .barra i {
    position: absolute;
    inset: 0;
    background: #a9aaad;
    transform: scaleX(var(--p));
    transform-origin: 0;
  }
  .barra .grave {
    background: var(--atencao);
  }
  .barra .hoje {
    background: var(--cor);
  }
  .barra .talvez {
    left: calc(var(--de) * 100% + 2px);
    right: auto;
    width: calc(var(--p) * 100%);
    border: 1px solid var(--tinta-3);
    border-radius: 0 5px 5px 0;
    background: repeating-linear-gradient(135deg, var(--tinta-3) 0 1.5px, #fff 1.5px 6px);
    transform: none;
  }
  b {
    font-weight: 600;
    text-align: right;
  }
  .num {
    text-align: right;
  }
  .num small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  @media (max-width: 760px) {
    li {
      grid-template-columns: minmax(0, 1fr) auto;
    }
    .barra {
      grid-area: 2 / 1 / 3 / 3;
    }
    li > .apoio {
      grid-column: 1 / 3;
    }
    .faz:empty {
      display: none;
    }
  }
</style>
