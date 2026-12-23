<script lang="ts">
  import { untrack } from 'svelte';
  import { busca, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { alta, partes } from '../nucleo/tempo';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { FUSO } from './dados';
  import { GASTOS, mesAno, nomeMes, type Financeiro, type Gasto, type TipoGasto } from './empresa';
  import Espera from '../pecas/novas/Espera.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import PopGasto, { type Escrito } from './PopGasto.svelte';
  import { posso } from './posso.svelte';

  /** O que se gastou no mês, contra o que entrou, e o que sobra. */
  const { novo = false }: { novo?: boolean } = $props();
  const esteMes = partes(Date.now(), FUSO).dia.slice(0, 7);
  let mes = $state(`${esteMes}-01`);
  const f = new Fonte<{ itens: Gasto[] }>(() => `/plataforma/gastos${busca({ mes: mes.slice(0, 7) })}`);
  const fin = new Fonte<Financeiro>(() => '/plataforma/financeiro?meses=12');
  let pop = $state.raw<{ g: Gasto | null; de?: Origem } | null>(null);
  $effect(() => {
    void mes;
    untrack(() => void f.olha());
  });
  $effect(() => untrack(() => void fin.olha()));
  $effect(() => {
    if (novo && posso('cobranca')) pop = { g: null };
  });
  const itens = $derived([...(f.v?.itens ?? [])].sort((a, b) => b.valor - a.valor));
  const gasto = $derived(itens.reduce((t, g) => t + g.valor, 0));
  const entrou = $derived(fin.v?.meses.find((m) => m.mes.slice(0, 7) === mes.slice(0, 7))?.recebido ?? null);
  const sobra = $derived(entrou === null ? null : entrou - gasto);
  const tipos = $derived((Object.keys(GASTOS) as TipoGasto[]).map((t) => ({ t, valor: itens.filter((g) => g.tipo === t).reduce((s, g) => s + g.valor, 0) })).filter((x) => x.valor).sort((a, b) => b.valor - a.valor));
  const inteiro = $derived(Math.max(1, gasto, entrou ?? 0));
  const TONS = ['#6c6e72', '#8d8f93', '#a9aaad', '#c2c3c5', '#d6d6d4', '#e6e6e3'];
  function anda(n: number): void {
    const [a, m] = mes.split('-').map(Number) as [number, number];
    mes = new Date(Date.UTC(a, m - 1 + n, 1)).toISOString().slice(0, 10);
  }
  async function guarda(g: Gasto | null, x: Escrito): Promise<void> {
    const n = g ? await pede<Gasto>('PATCH', `/plataforma/gastos/${g.id}`, { versao: g.versao, nome: x.nome, valor: x.valor, tipo: x.tipo, desde_sempre: x.desde_sempre }, { repete: false }) : await pede<Gasto>('POST', '/plataforma/gastos', { id: uuid7(), mes: mes.slice(0, 7), nome: x.nome, valor: x.valor, tipo: x.tipo, todo_mes: x.todo_mes }, { repete: true });
    avisos.mostra(g ? `${x.nome}: mudado.` : `${x.nome}: ${reais(x.valor)} lançados.`, g ? () => void pede('PATCH', `/plataforma/gastos/${g.id}`, { versao: n.versao, nome: g.nome, valor: g.valor, tipo: g.tipo }, { repete: false }).then(f.olha, ruim) : () => void tira(n, false));
    void f.olha();
  }
  const ruim = (e: unknown): void => avisos.ruim(recado(e));
  async function tira(g: Gasto, volta = true): Promise<void> {
    try {
      await pede('DELETE', `/plataforma/gastos/${g.id}${busca({ versao: g.versao })}`, undefined, { repete: false });
      const parou = g.todo_mes && g.mes.slice(0, 7) < esteMes;
      avisos.mostra(parou ? `${g.nome}: não conta mais de ${nomeMes(esteMes)} em diante.` : `${g.nome}: tirado.`, volta ? () => void (parou ? pede('PATCH', `/plataforma/gastos/${g.id}`, { versao: g.versao + 1, ate: g.ate ?? null }, { repete: false }) : pede('POST', '/plataforma/gastos', { id: uuid7(), mes: g.mes.slice(0, 7), nome: g.nome, valor: g.valor, tipo: g.tipo, todo_mes: g.todo_mes }, { repete: true })).then(f.olha, ruim) : undefined);
      await f.olha();
    } catch (e) {
      ruim(e);
    }
  }
  function fecha(): void {
    pop = null;
    if (novo) location.replace('#gastos');
  }
</script>

<Faixa><div class="mes"><button class="bt solto so" aria-label="Mês anterior" onclick={() => anda(-1)}><Icone nome="esq" /></button><h2>{mesAno(mes)}</h2><button class="bt solto so" aria-label="Próximo mês" onclick={() => anda(1)}><Icone nome="dir" /></button></div><span class="cresce"></span>{#if posso('cobranca')}<button class="bt tinta" onclick={(e) => (pop = { g: null, de: origemDe(e) })}>Lançar gasto</button>{/if}</Faixa>
<div class="pagina-p tudo">
  <Espera {f} n={6} />
  {#if f.v}
    <section>
      <p class="frase">{#if entrou !== null}Entraram {reais(entrou)} e saíram {reais(gasto)}. {#if sobra! >= 0}Sobram <b>{reais(sobra!)}</b>.{:else}Faltam <b class="falta">{reais(-sobra!)}</b> para o mês se pagar.{/if}{:else}Em {nomeMes(mes)} saíram {reais(gasto)}.{/if}</p>
      {#if itens.length}<div class="tira" aria-hidden="true">{#each tipos as x, i (x.t)}<i style:flex-grow={x.valor / inteiro} style:background={TONS[i]}></i>{/each}{#if sobra !== null && sobra > 0}<i class="sobra" style:flex-grow={sobra / inteiro}></i>{/if}</div>
        {#if entrou !== null && sobra! < 0}<div class="ate" style:--p="{(entrou / inteiro) * 100}%" aria-hidden="true"><span>o que entrou</span></div>{/if}
        <ul class="legenda">{#each tipos as x, i (x.t)}<li><i style:background={TONS[i]}></i>{GASTOS[x.t]} <b>{reais(x.valor)}</b></li>{/each}{#if sobra !== null && sobra > 0}<li><i class="sobra"></i>Sobra <b>{reais(sobra)}</b></li>{/if}</ul>{/if}
    </section>
    {#if itens.length}<Tabela nome="Gastos de {nomeMes(mes)}" vez={itens}>
      {#snippet alto()}<th>Gasto</th><th>Tipo</th><th class="larga">Quando</th><th class="num">Valor</th>{/snippet}
      {#snippet linhas()}{#each itens as g (g.id)}<tr class={{ toca: posso('cobranca') }} data-id={g.id} onclick={posso('cobranca') ? naLinha((e) => (pop = { g, de: origemDe(e) })) : undefined}><td class="um">{#if posso('cobranca')}<button class="nome" onclick={(e) => (pop = { g, de: origemDe(e) })}>{g.nome}</button>{:else}{g.nome}{/if}</td><td class="tres">{GASTOS[g.tipo]}</td><td class="larga apagado">{g.todo_mes ? 'Todo mês' : `Só em ${nomeMes(g.mes)}`}</td><td class="num dois">{reais(g.valor)}</td></tr>{/each}{/snippet}
    </Tabela>{:else}<Vazio titulo="Nenhum gasto em {nomeMes(mes)}" texto="Lance o servidor, as ferramentas e as pessoas. O que é de todo mês entra sozinho nos próximos.">{#if posso('cobranca')}<button class="bt tinta" onclick={(e) => (pop = { g: null, de: origemDe(e) })}>Lançar o primeiro</button>{/if}</Vazio>{/if}
  {/if}
</div>
{#if pop}<PopGasto g={pop.g} mes={alta(nomeMes(mes))} {esteMes} de={pop.de} onfecha={fecha} onguarda={(x) => guarda(pop!.g, x)} ontira={() => void tira(pop!.g!)} />{/if}

<style>
  .mes {
    display: flex;
    align-items: center;
    gap: 2px;
    margin-left: -8px;
  }
  h2 {
    min-width: 168px;
    text-align: center;
  }
  .tudo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 24px;
    max-width: 1180px;
    padding-top: 26px;
  }
  .frase {
    max-width: 34ch;
    font-size: clamp(22px, 2.6vw, 30px);
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.2;
  }
  .falta {
    color: var(--atencao);
  }
  .frase b {
    font-weight: inherit;
  }
  .tira {
    display: flex;
    gap: 2px;
    height: 28px;
    margin-top: 20px;
    border-radius: 6px;
    overflow: hidden;
  }
  .sobra.sobra {
    background: var(--cor);
  }
  .ate {
    position: relative;
    height: 22px;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .ate span {
    position: absolute;
    right: calc(100% - var(--p));
    padding: 4px 6px 0 0;
    border-right: 2px solid var(--cor);
  }
  .legenda {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 22px;
    margin-top: 12px;
    color: var(--tinta-2);
  }
  .legenda li {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .legenda i {
    width: 10px;
    height: 10px;
    border-radius: 3px;
  }
  .legenda b {
    color: var(--tinta);
    font-weight: 600;
  }
  .nome {
    font-weight: 600;
  }
</style>
