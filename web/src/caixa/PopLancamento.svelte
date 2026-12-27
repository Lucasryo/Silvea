<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { qualParcela, type Lancamento } from '../dinheiro/tipos';
  import { reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCheio, diaCurto, diaFalado, horaDe } from '../nucleo/tempo';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Aconteceu from '../pecas/novas/Aconteceu.svelte';
  import Valor from '../pecas/novas/Valor.svelte';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import DoPagamento from '../recibos/DoPagamento.svelte';
  import { temPapel, voltou } from '../recibos/regra';
  import Selo from './Selo.svelte';
  import { formaDe, nomeCategoria } from './rio';
  /** De onde veio este valor, e o que dá para fazer com ele. `irmas` são as outras parcelas que caem neste mês. */
  const { l, irmas = [], de, onfecha, onvai }: { l: Lancamento; irmas?: Lancamento[]; de: Origem; onfecha: () => void; onvai: (q: 'confirmar' | 'cancelar' | 'devolver' | 'ver' | 'acertar' | 'desconto', l: Lancamento, de: Origem) => void } = $props();
  const entra = $derived(l.tipo === 'entrada');
  const pode = $derived(sessao.pode('EditarFinanceiro') && l.situacao !== 'cancelado');
  const corrige = $derived(pode && l.situacao === 'confirmado' && !l.estorno_de);
  const abate = $derived(pode && entra && l.situacao === 'previsto');
  const semTaxa = $derived(corrige && entra && !l.taxa && (l.forma === 'credito' || l.forma === 'debito'));
  const fatos = $derived(
    ([
      ['Convênio', l.convenio?.nome],
      ['Categoria', nomeCategoria(l.categoria)],
      ['Forma', l.forma ? formaDe(l.forma) : 'Ainda sem forma'],
      ['Por quê', l.resto_de ? 'Pagou a menos, e isto é o que falta' : l.credito_de ? `Pagou a mais. É crédito ${l.paciente ? 'da pessoa' : ''}`.trim() : null],
      ['Parcela', qualParcela(l, '') || null],
      ['Vence em', `${diaCheio(l.vence_em)}${l.situacao === 'previsto' && !diaFalado(l.vence_em, sessao.hoje).includes(',') ? `, ${diaFalado(l.vence_em, sessao.hoje)}` : ''}`],
      ['Confirmado', l.confirmado_em && `${diaCheio(l.dia)}, ${horaDe(l.confirmado_em, sessao.fuso)}${l.pelo_banco ? ', pelo banco' : ''}`],
      ['Já devolvido', l.devolvido ? reais(l.devolvido) : null],
      ['Motivo', l.cancelado_motivo],
    ] as [string, string | null | undefined][]).filter((f): f is [string, string] => Boolean(f[1])),
  );
</script>

<Pop titulo={entra ? 'Entrada' : 'Saída'} sub={l.descricao} tipo="gaveta" {de} largura={440} {onfecha}>
  {#snippet children()}
    <div class="alto"><Valor v={entra ? l.valor : -l.valor} /><Selo {l} /></div>
    {#if l.taxa}<p class="taxa"><span>Taxa do cartão ou boleto</span><b>{'\u2212'} {reais(l.taxa)}</b><span>Fica para a clínica</span><b>{reais(l.valor - l.taxa)}</b></p>{/if}
    {#if semTaxa}<div class="taxa sem"><span>Entrou sem a taxa da maquininha.</span><button class="bt" onclick={(e) => onvai('acertar', l, origemDe(e))}>Pôr a taxa</button></div>{/if}
    <dl>
      {#if l.paciente}<div><dt>{pal.Um}</dt><dd><Pessoa id={l.paciente.id} nome={l.paciente.nome} /></dd></div>{/if}
      {#each fatos as [k, v] (k)}<div><dt>{k}</dt><dd>{alta(v)}{#if k === 'Forma' && corrige}<button class="bt link" onclick={(e) => onvai('acertar', l, origemDe(e))}>Corrigir</button>{/if}</dd></div>{/each}
      {#if l.desconto || abate}<div><dt>Desconto</dt><dd>{l.desconto ? reais(l.desconto) : ''}{#if abate}<button class="bt link" onclick={(e) => onvai('desconto', l, origemDe(e))}>{l.desconto ? 'Mudar' : 'Dar desconto'}</button>{/if}</dd></div>{/if}
    </dl>
    {#if temPapel(l)}<DoPagamento p={{ id: l.id, valor: l.valor, dia: l.dia, paciente: l.paciente, volta: voltou(l) }} />{/if}
    {#if temPapel(l) && !voltou(l) && sessao.pode('VerFinanceiro')}{#await import('../notas/DaNota.svelte') then { default: DaNota }}<DaNota p={{ id: l.id, valor: l.valor, dia: l.dia, paciente: l.paciente }} />{/await}{/if}
    {#if irmas.length}
      <h3>Outras parcelas neste mês</h3>
      <ul>{#each irmas as x (x.id)}<li><button onclick={(e) => onvai('ver', x, origemDe(e))}><span>{diaCurto(x.dia)}</span><span class="cresce apoio">{qualParcela(x, '')}</span><Selo l={x} /><b>{reais(x.valor)}</b></button></li>{/each}</ul>
    {/if}
    {#if l.orcamento_id && sessao.pode('VenderPacote')}<button class="bt todo" onclick={() => rota.vai(`/orcamentos/${l.orcamento_id}`)}>Abrir o orçamento de onde veio</button>{/if}
    <Aconteceu alvo={l.id} />
  {/snippet}
  {#snippet pe(fecha)}
    {#if pode}
      <button class="bt" onclick={(e) => onvai('cancelar', l, origemDe(e))}>Cancelar lançamento</button><span class="cresce"></span>
      {#if entra && l.situacao === 'confirmado' && l.valor > (l.devolvido ?? 0)}<button class="bt" onclick={(e) => onvai('devolver', l, origemDe(e))}>Devolver</button>{/if}
      {#if l.situacao === 'previsto'}<button class="bt tinta" data-foco onclick={(e) => onvai('confirmar', l, origemDe(e))}>{entra ? 'Confirmar que entrou' : 'Confirmar que saiu'}</button>{/if}
    {:else}<button class="bt" onclick={fecha}>Fechar</button>{/if}
  {/snippet}
</Pop>

<style>
  .alto {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .alto :global(.valor) {
    font-size: 28px;
  }
  .taxa {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 6px;
    margin-top: 14px;
    padding: 11px 13px;
    border-radius: var(--r);
    background: var(--nevoa);
    font-size: 13px;
  }
  .taxa b {
    text-align: right;
  }
  .sem {
    align-items: center;
  }
  dd .link {
    margin-right: -10px;
  }
  dl {
    margin: 14px 0 18px;
    border-block: 1px solid var(--linha);
  }
  dl > div {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    min-height: 40px;
  }
  dl > div + div {
    border-top: 1px solid var(--linha);
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    padding: 6px 0;
    font-weight: 500;
    text-align: right;
  }
  h3 {
    margin-bottom: 4px;
    font-size: 13px;
  }
  ul {
    margin: 0 -10px 18px;
  }
  li button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: max(42px, var(--alvo));
    padding: 0 10px;
    border-radius: var(--r);
  }
  li button:hover {
    background: var(--nevoa);
  }
  b {
    font-weight: 600;
  }
</style>
