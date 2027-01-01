<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { formaDe, nomeCategoria } from '../caixa/rio';
  import { nomeMes, somaMes } from '../dinheiro/mes';
  import type { Direcao, Numero } from '../dinheiro/tipos';
  import Tubo from '../dinheiro/Tubo.svelte';
  import { comSinal, reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { diaCurto } from '../nucleo/tempo';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Dias from './Dias.svelte';
  import { contra } from './leitura';
  /** De onde o número veio: os dias, as partes contra o mês passado, e o caminho até os lançamentos. */
  export type Qual = 'entrou' | 'saiu' | 'vai_entrar' | 'sobra' | 'hoje' | 'como';
  const { d, qual, de, onfecha }: { d: Direcao; qual: Qual; de: Origem; onfecha: () => void } = $props();
  const antes = $derived(nomeMes(somaMes(d.mes, -1)));
  const ate = $derived(d.ate ? (d.acabou ? `Em ${nomeMes(d.mes)} inteiro` : `De 01 a ${diaCurto(d.ate)}`) : '');
  const n = $derived<Numero | null>(qual === 'entrou' ? d.entrou : qual === 'saiu' ? d.saiu : null);
  const maior = $derived(Math.max(1, ...(n?.partes ?? []).flatMap((p) => [p.valor, p.antes])));
  const titulo = $derived({ entrou: `Entrou: ${reais(d.entrou.valor)}`, saiu: `Saiu: ${reais(d.saiu.valor)}`, vai_entrar: `Vai entrar: ${reais(d.vai_entrar.valor)}`, sobra: `${d.sobra.valor < 0 ? 'Faltou' : 'Sobra'}: ${reais(Math.abs(d.sobra.valor))}`, hoje: 'Hoje, até agora', como: 'Como comparamos' }[qual]);
  const sub = $derived(n ? n.antes ? `${ate}, ${n.valor === n.antes ? 'igual a' : `${contra(n, reais)} que em`} ${antes}${d.acabou ? '' : ` até ${d.antes_ate ? diaCurto(d.antes_ate) : 'o mesmo dia'}`}` : ate : qual === 'sobra' ? d.sobra.antes ? `${ate}, ${contra(d.sobra, reais)}${d.sobra.valor === d.sobra.antes ? ' a' : ' que em'} ${antes}` : ate : qual === 'vai_entrar' ? 'O que está previsto e ninguém confirmou ainda' : '');
  const conta = $derived<[string, number, number | null][]>([['Entrou', d.entrou.valor, d.entrou.antes], ['Taxas do cartão', -d.taxas.valor, -d.taxas.antes], ['Saiu', -d.saiu.valor, -d.saiu.antes], ['Sobra', d.sobra.valor, d.sobra.antes]]);
  const sinal = (v: number): string => (v < 0 ? comSinal(v) : reais(v));
</script>

<Pop {titulo} capa={qual === 'como' ? 'grafico' : undefined} {sub} tipo={n ? 'gaveta' : 'lado'} largura={n ? 500 : 420} {de} {onfecha}>
  {#snippet children()}
    {#if n}
      {#if qual === 'entrou' && d.dias.length}<Dias v={d.dias} media={d.por_dia.valor} abertos={d.dias_abertos.valor} />{/if}
      <h3>{qual === 'entrou' ? 'Como entrou' : 'Para onde foi'}</h3>
      <ul>{#each n.partes as p, i (p.nome)}<li class="sobe" style:--i={i}><span class="linha larga"><b>{qual === 'entrou' ? formaDe(p.nome) : nomeCategoria(p.nome)}</b><b>{reais(p.valor)}</b></span><Tubo p={p.valor / maior} marca={p.antes ? p.antes / maior : null} cor={qual === 'entrou' ? 'var(--cor)' : 'var(--tinta-2)'} />{#if p.antes}<small>{contra(p, reais)}{p.valor === p.antes ? ' a' : ' que em'} {antes}</small>{:else if n.antes}<small>não apareceu em {antes}</small>{/if}</li>{:else}<li class="apoio">Nada confirmado ainda.</li>{/each}</ul>
      <p class="miudo">{#if n.antes}O traço escuro é {antes}{d.acabou ? '' : ' no mesmo dia'}.{' '}{/if}As partes somam {reais(n.valor)}.</p>
      <button class="bt todo" onclick={() => rota.vai(`/caixa?mes=${d.mes}&ver=${qual}`)}>Ver os lançamentos no caixa</button>
      {#if !d.acabou}<p class="miudo meio">O caixa mostra também o dia de hoje.</p>{/if}
    {:else if qual === 'sobra'}
      <table><thead><tr><th><span class="so-leitor">Parte</span></th><th>{nomeMes(d.mes)}</th><th>{antes}</th></tr></thead><tbody>{#each conta as [k, v, a], i (k)}<tr class={{ soma: i === 3 }}><th scope="row">{k}</th><td>{sinal(v)}</td><td>{a === null ? '' : sinal(a)}</td></tr>{/each}</tbody></table>
      <p class="apoio">É o resultado do período, não o saldo do banco.</p>
      <button class="bt todo" onclick={() => rota.vai(`/caixa?mes=${d.mes}`)}>Ver o mês no caixa</button>
    {:else if qual === 'vai_entrar'}
      <dl><div><dt>Entra até o fim do mês</dt><dd>{reais(d.vai_entrar.valor - d.vai_entrar.atrasado)}</dd></div><div><dt>Já venceu</dt><dd class={{ falta: d.vai_entrar.atrasado }}>{reais(d.vai_entrar.atrasado)}</dd></div><div><dt>Ainda sai</dt><dd>{comSinal(-d.vai_sair.valor)}</dd></div></dl>
      <p class="apoio">É previsão. Só vira dinheiro quando alguém confirma.</p>
      <button class="bt todo" onclick={() => rota.vai(`/caixa?mes=${d.mes}&ver=a_entrar`)}>Ver o que falta entrar</button>
    {:else if qual === 'hoje' && d.hoje}
      <dl><div><dt>Entrou</dt><dd>{reais(d.hoje.entrou)}</dd></div><div><dt>Saiu</dt><dd>{reais(d.hoje.saiu)}</dd></div></dl>
      <p class="apoio">O dia de hoje fica fora da comparação, porque ainda não acabou. Ele já conta na previsão.</p>
      <button class="bt todo" onclick={() => rota.vai('/caixa')}>Ver o caixa de hoje</button>
    {:else if qual === 'como'}
      <div class="como">
        <p><b>Mesmo pedaço do mês.</b> {d.ate ? `${ate}, contra ${antes}${d.antes_ate ? ` até ${diaCurto(d.antes_ate)}` : ''}.` : ''}</p>
        <p><b>Por dia aberto.</b> Foram {d.dias_abertos.valor} dias abertos agora e {d.dias_abertos.antes} antes. A frase do alto usa o valor por dia, para feriado e fim de semana não enganarem.</p>
        <p><b>Só o que foi confirmado.</b> O previsto aparece à parte, e nunca soma no que entrou.</p>
        <p><b>Agenda ocupada.</b> É o tempo com {pal.um} marcado dividido pelo tempo aberto da agenda. Cancelado não conta, e bloqueio não é tempo aberto.</p>
      </div>
    {/if}
  {/snippet}
</Pop>

<style>
  h3 {
    margin: 22px 0 12px;
  }
  ul {
    display: grid;
    gap: 16px;
    margin-bottom: 14px;
  }
  li {
    display: grid;
    gap: 7px;
  }
  b {
    font-weight: 600;
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .todo {
    margin-top: 14px;
  }
  .meio {
    margin-top: 8px;
    text-align: center;
  }
  table {
    width: 100%;
    margin-bottom: 12px;
    border-collapse: collapse;
    font-variant-numeric: tabular-nums;
  }
  th,
  td {
    padding: 9px 0;
    text-align: right;
    font-weight: 500;
  }
  thead th {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  tbody th {
    text-align: left;
    font-weight: 400;
  }
  tbody tr {
    border-top: 1px solid var(--linha);
  }
  td:last-child {
    color: var(--tinta-2);
  }
  .soma th,
  .soma td {
    font-weight: 600;
    color: var(--tinta);
  }
  dl {
    display: grid;
    gap: 10px;
    margin: 6px 0 14px;
  }
  dl div {
    display: flex;
    justify-content: space-between;
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    font-weight: 600;
  }
  .falta {
    color: var(--atencao);
  }
  .como {
    display: grid;
    gap: 12px;
  }
</style>
