<script lang="ts">
  import type { Mes } from '../dinheiro/tipos';
  import { mesFalado } from '../dinheiro/mes';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { cento, leCento, reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCurto, diaFalado } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Centavos, Dia } from '../nucleo/tipos';
  import { formaDe } from '../caixa/rio';

  /** Do vendido ao que caiu na conta: a taxa de cada forma contra a combinada, e o dia em que cada depósito era para cair. */
  interface Passou { dia: Dia; bruto: Centavos; cobrada: Centavos; certa: Centavos }
  interface Grupo { forma: string; parcelas: number; vendas: number; bruto: Centavos; taxa: Centavos; cobra: number; combinada: number | null; a_mais: Centavos; passaram: Passou[] }
  interface Dado {
    vendido: Centavos; taxa: Centavos; a_mais: Centavos; grupos: Grupo[];
    dias: { dia: Dia; esperado: Centavos; caiu: Centavos | null; como: 'certo' | 'diferente' | 'falta' | 'a_cair' | 'sem_extrato' }[];
    fora_do_caixa: { quantas: number; soma: Centavos; itens: { dia: Dia; valor: Centavos }[] };
  }
  const { mes }: { mes: Mes } = $props();
  let d = $state.raw<Dado | null>(null);
  let erro = $state('');
  let muda = $state<string | null>(null);
  let texto = $state('');
  let indo = $state(false);
  const edita = sessao.pode('EditarFinanceiro');
  const busca = async (): Promise<void> => {
    const m = mes;
    try {
      const r = await le<Dado>(`/extrato/maquininha?mes=${m}`);
      if (m === mes) [d, erro] = [r, ''];
    } catch (e) {
      erro = recado(e);
    }
  };
  $effect(() => {
    void mes;
    void busca();
  });
  const chave = (g: Grupo): string => `${g.forma}${g.parcelas}`;
  const nome = (g: Grupo): string => `${formaDe(g.forma)}${g.parcelas > 1 ? ` em ${g.parcelas} vezes` : g.forma === 'credito' ? ' à vista' : ''}`;
  async function combina(g: Grupo, taxa: number | null): Promise<void> {
    if (taxa === null || taxa > 5000) return;
    indo = true;
    try {
      await pede('PUT', '/extrato/maquininha/combinado', { forma: g.forma, de: g.parcelas, ate: g.parcelas, taxa });
      muda = null;
      await busca();
    } catch (e) {
      avisos.ruim(recado(e));
    }
    indo = false;
  }
  const caidos = $derived(d?.dias.filter((x) => x.como === 'certo') ?? []);
  const errados = $derived(d?.dias.filter((x) => x.como === 'diferente' || x.como === 'falta') ?? []);
  const vem = $derived(d?.dias.filter((x) => x.como === 'a_cair') ?? []);
  const soma = (v: { esperado: Centavos }[]): Centavos => v.reduce((t, x) => t + x.esperado, 0);
</script>

{#if erro}<p class="erro pad" role="alert">{erro}</p>
{:else if d && !d.vendido && !d.dias.length}<p class="apoio pad">Nenhuma venda da maquininha em {mesFalado(mes, sessao.hoje)}.</p>
{:else if d}
  <p class="frase">{#if d.vendido}Você vendeu <b>{reais(d.vendido)}</b> na maquininha, e ela ficou com <b>{reais(d.taxa)}</b>, {cento(Math.round((d.taxa * 10_000) / d.vendido))}.{' '}{/if}{#if d.a_mais}<b class="pesa">{reais(d.a_mais)} acima da taxa combinada.</b>{:else if d.grupos.some((g) => g.combinada !== null)}Nenhuma venda passou da taxa combinada.{/if}</p>
  <ul>
    {#each d.grupos as g (chave(g))}
      <li>
        <span class="cresce"><b>{nome(g)}</b><small>{plural(g.vendas, 'venda', 'vendas')}, {reais(g.bruto)}</small></span>
        <span class="taxa"><b>{cento(g.cobra)}</b><small>{g.combinada === null ? 'é o que mais cobra' : `combinado ${cento(g.combinada)}`}</small></span>
        {#if muda === chave(g)}
          <form class="surge" onsubmit={(e) => { e.preventDefault(); void combina(g, leCento(texto)); }}>
            <!-- svelte-ignore a11y_autofocus -->
            <input class="entrada" autofocus aria-label="Taxa combinada de {nome(g)}, em %" inputmode="decimal" maxlength="6" bind:value={texto} /><button class="bt tinta" disabled={indo || leCento(texto) === null}>Guardar</button>
          </form>
        {:else if edita}
          {#if g.combinada === null}<button class="bt" disabled={indo} aria-label="{cento(g.cobra)} em {nome(g)} é o combinado" onclick={() => combina(g, g.cobra)}>É o combinado</button>{/if}
          <button class="bt solto" aria-label="{g.combinada === null ? 'Dizer' : 'Mudar'} a taxa de {nome(g)}" onclick={() => { muda = chave(g); texto = cento(g.combinada ?? g.cobra).replace('%', ''); }}>{g.combinada === null ? 'É outra' : 'Mudar'}</button>
        {/if}
        {#if g.a_mais}<p class="passou"><b>{reais(g.a_mais)} a mais</b> em {plural(g.passaram.length, 'venda', 'vendas')}: {g.passaram.slice(0, 3).map((p) => `${diaCurto(p.dia)}, ${reais(p.bruto)}, cobrou ${reais(p.cobrada)} em vez de ${reais(p.certa)}`).join('; ')}.</p>{/if}
      </li>
    {/each}
  </ul>
  <div class="caiu">
    {#if caidos.length}<p>{plural(caidos.length, 'depósito caiu certo', 'depósitos caíram certos')}, {reais(soma(caidos))}.</p>{/if}
    {#each errados as x (x.dia)}<p class="pesa">{alta(diaFalado(x.dia, sessao.hoje))}: era para cair {reais(x.esperado)}{x.caiu === null ? ', e não apareceu no extrato.' : `, caiu ${reais(x.caiu)}.`}</p>{/each}
    {#if vem.length}<p>Ainda vai cair {reais(soma(vem))}, o próximo {diaFalado(vem[0]!.dia, sessao.hoje)}.</p>{/if}
    {#if d.fora_do_caixa.quantas}<p>{plural(d.fora_do_caixa.quantas, 'venda passou na maquininha e não está no caixa', 'vendas passaram na maquininha e não estão no caixa')}: {d.fora_do_caixa.itens.slice(0, 3).map((x) => `${reais(x.valor)} em ${diaCurto(x.dia)}`).join(', ')}{d.fora_do_caixa.quantas > 3 ? ' e outras' : ''}.</p>{/if}
  </div>
{/if}

<style>
  .pad,
  .frase {
    padding: 14px;
  }
  .frase {
    font-size: 15px;
    border-bottom: 1px solid var(--linha);
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 12px;
    min-height: 56px;
    padding: 6px 10px 6px 14px;
    border-bottom: 1px solid var(--linha);
  }
  li b {
    display: block;
    font-weight: 550;
  }
  .cresce {
    min-width: 140px;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .taxa {
    text-align: right;
  }
  form {
    display: flex;
    gap: 6px;
  }
  form .entrada {
    width: 84px;
  }
  .passou {
    flex-basis: 100%;
    padding-bottom: 6px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .passou b {
    display: inline;
    color: var(--atencao);
  }
  .pesa {
    color: var(--atencao);
  }
  .caiu {
    display: grid;
    gap: 4px;
    padding: 12px 14px;
    color: var(--tinta-2);
    font-size: 13px;
  }
</style>
