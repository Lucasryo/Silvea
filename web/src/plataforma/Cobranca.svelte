<script lang="ts">
  import { posso } from './posso.svelte';
  import { onMount } from 'svelte';
  import type { ClinicaDaPlataforma, Plano } from '../gestao/tipos';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { alta, diaCurto, MESES } from '../nucleo/tempo';
  import { plural, semAcento } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Acha from '../pecas/novas/Acha.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Quem from '../pecas/novas/Quem.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import PopRecebi, { type Marcada } from './PopRecebi.svelte';
  import Planos from './Planos.svelte';
  import { atraso, type Fatura, type Mes } from './sistema';

  /** Quem pagou, quem falta e quanto entra. Quem assina paga sozinho pelo Stripe; das outras, quem diz que recebeu é uma pessoa. Ninguém é suspenso sozinho. */
  interface Props { aba: 'mes' | 'assinaturas' | 'notas' | 'cupons' | 'planos'; novo?: boolean; /** Chega só com as atrasadas. */ atrasadas?: boolean; planos: Plano[]; casas: ClinicaDaPlataforma[]; onplano: (p: Plano) => void; onplanos: (l: Plano[]) => void; onclinica: (id: Id) => void }
  const { aba, novo: cupomNovo = false, atrasadas = false, planos, casas, onplano, onplanos, onclinica }: Props = $props();
  let v = $state.raw<Mes | null>(null);
  let erro = $state('');
  // svelte-ignore state_referenced_locally
  let so = $state<'todas' | 'faltam' | 'atrasadas'>(atrasadas ? 'atrasadas' : 'todas');
  let busca = $state('');
  let pop = $state.raw<{ id: Id; de: Origem } | null>(null);
  let novo = $state.raw<Origem | null>(null);
  let cupom = $state.raw<{ de?: Origem } | null>(null);
  /** O que se vende e o que entra são dois lugares do menu, com duas abas cada um. */
  const vende = $derived(aba === 'planos' || aba === 'cupons');
  // As duas abas são a mesma tela: o atalho chega com ela já aberta.
  $effect(() => {
    if (cupomNovo && posso('cobranca')) cupom = {};
  });
  function fechaCupom(): void {
    cupom = null;
    if (cupomNovo) location.replace('#cupons');
  }
  async function carrega(mes?: string): Promise<void> {
    try {
      v = await le<Mes>(`/plataforma/cobranca${mes ? `?mes=${mes.slice(0, 7)}` : ''}`);
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => void carrega());
  const outro = (n: number): string => {
    const [a, m] = v!.mes.split('-').map(Number) as [number, number];
    return new Date(Date.UTC(a, m - 1 + n, 1)).toISOString().slice(0, 10);
  };
  const nomeMes = (d: string): string => MESES[Number(d.slice(5, 7)) - 1]!;
  const itens = $derived(v?.itens ?? []);
  const paga = $derived(itens.filter((f) => f.situacao === 'paga'));
  const falta = $derived(itens.filter((f) => f.situacao === 'aberta'));
  const tarde = $derived(falta.filter((f) => atraso(f, v!.hoje) > 0));
  const soma = (l: Fatura[]): number => l.reduce((t, f) => t + f.valor, 0);
  const vistas = $derived((so === 'faltam' ? falta : so === 'atrasadas' ? tarde : itens).filter((f) => semAcento(`${f.nome} ${f.responsavel}`).includes(semAcento(busca.trim()))));
  const aberta = $derived(itens.find((f) => f.id === pop?.id));
  const maior = $derived(Math.max(1, ...(v?.meses ?? []).map((m) => m.recebido)));
  async function marca(f: Fatura, m: Marcada, volta = true): Promise<void> {
    try {
      const r = await pede<Pick<Fatura, 'situacao' | 'valor' | 'em' | 'como' | 'versao'>>('PUT', `/plataforma/cobranca/${f.id}/${v!.mes.slice(0, 7)}`, { versao: f.versao, ...m }, { repete: false });
      const n = { ...f, ...r };
      v = { ...v!, itens: v!.itens.map((x) => (x.id === f.id ? n : x)), meses: v!.meses.map((x) => (x.mes === v!.mes ? { ...x, recebido: x.recebido + (n.situacao === 'paga' ? n.valor : 0) - (f.situacao === 'paga' ? f.valor : 0) } : x)) };
      avisos.mostra(m.situacao === 'paga' ? `${f.nome}: ${reais(m.valor)} recebidos.` : m.situacao === 'perdoada' ? `${f.nome}: mensalidade perdoada.` : `${f.nome}: em aberto de novo.`, volta ? () => void marca(n, { situacao: f.situacao, valor: f.valor, em: f.em, como: f.como }, false) : undefined);
    } catch (e) {
      avisos.ruim(recado(e));
      if (ehErro(e, 'versao_antiga')) await carrega(v!.mes);
    }
  }
</script>

<Faixa>
  <Abas nome={vende ? 'Planos e cupons' : 'Mensalidades'} opcoes={vende ? [{ v: 'planos', t: 'Planos', ponto: planos.some((p) => p.no_site && p.preco <= 0) }, { v: 'cupons', t: 'Cupons' }] : [{ v: 'mes', t: 'Mês a mês' }, { v: 'assinaturas', t: 'Assinaturas' }, ...(posso('cobranca') ? [{ v: 'notas' as const, t: 'Notas' }] : [])]} valor={aba} onmuda={(x) => (location.hash = x === 'mes' ? 'cobranca' : x)} naFaixa />
  <span class="cresce"></span>
  {#if aba === 'planos'}{#if posso('cobranca')}<button class="bt tinta" onclick={(e) => (novo = origemDe(e))}>Criar plano</button>{/if}{:else if aba === 'cupons'}{#if posso('cobranca')}<button class="bt tinta" onclick={(e) => (cupom = { de: origemDe(e) })}>Criar cupom</button>{/if}{:else}<Acha bind:valor={busca} nome="Achar clínica" dica="Achar clínica" />{/if}
</Faixa>
{#if aba === 'planos'}<Planos {planos} {casas} {onplano} {onplanos} criar={novo} onfechou={() => (novo = null)} />
{:else if aba === 'cupons'}<div class="pagina-p">{#await import('./Cupons.svelte') then { default: Cupons }}<Cupons {planos} {onclinica} criar={cupom} onfechou={fechaCupom} />{/await}</div>
{:else if aba === 'assinaturas'}<div class="pagina-p">{#await import('./Assinaturas.svelte') then { default: Assinaturas }}<Assinaturas {busca} {onclinica} />{/await}</div>
{:else if aba === 'notas'}<div class="pagina-p">{#await import('./Notas.svelte') then { default: Notas }}<Notas {busca} {onclinica} />{/await}</div>
{:else}
  <div class="pagina-p">
    {#if erro && !v}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => carrega()}>Tentar de novo</button></p>
    {:else if !v}<Osso n={8} />
    {:else}
      <div class="alto">
        <div class="mes"><button class="bt solto so" aria-label="Mês anterior" onclick={() => carrega(outro(-1))}><Icone nome="esq" /></button><h2>{alta(nomeMes(v.mes))} de {v.mes.slice(0, 4)}</h2><button class="bt solto so" aria-label="Próximo mês" onclick={() => carrega(outro(1))}><Icone nome="dir" /></button></div>
        <div class="soma"><p><b>{reais(soma(paga))}</b> de {reais(soma(paga) + soma(falta))} recebidos</p><span class="barra" style:--p="{(soma(paga) / Math.max(1, soma(paga) + soma(falta))) * 100}%" aria-hidden="true"></span><p class="apoio">{tarde.length ? `${plural(tarde.length, 'atrasada', 'atrasadas')}, ${reais(soma(tarde))}` : falta.length ? `${plural(falta.length, 'ainda vence', 'ainda vencem')}` : itens.length ? 'Todas em dia' : ''}</p></div>
        <div class="meses" role="img" aria-label="Recebido por mês: {v.meses.map((m) => `${nomeMes(m.mes)} ${reais(m.recebido)}`).join(', ')}">{#each v.meses as m (m.mes)}<span title="{alta(nomeMes(m.mes))}: {reais(m.recebido)}"><i class={{ vez: m.mes === v.mes }} style:height="{Math.max(2, (m.recebido / maior) * 34)}px"></i>{nomeMes(m.mes).slice(0, 3)}</span>{/each}</div>
      </div>
      <div class="linha quebra filtros">{#each [{ v: 'todas', t: 'Todas', n: itens.length }, { v: 'faltam', t: 'Faltam', n: falta.length }, { v: 'atrasadas', t: 'Atrasadas', n: tarde.length }] as const as o (o.v)}<button class="pilula" aria-pressed={so === o.v} onclick={() => (so = o.v)}>{o.t}, {o.n}</button>{/each}</div>
      {#if vistas.length}<Tabela nome="Mensalidades de {nomeMes(v.mes)}" vez={so}>
        {#snippet alto()}<th>Clínica</th><th>Vence</th><th>Como está</th><th class="num">Valor</th><th><span class="so-leitor">Ação</span></th>{/snippet}
        {#snippet linhas()}{#each vistas as f (f.id)}
          {const d = $derived(atraso(f, v!.hoje))}
          <tr class="toca" data-id={f.id} onclick={naLinha((e) => (pop = { id: f.id, de: origemDe(e) }))}>
            <td class="um"><Quem nome={f.nome} sub="{f.plano}{f.combinado ? ', valor combinado' : ''}" onabre={(e) => (pop = { id: f.id, de: origemDe(e) })} /></td>
            <td class="larga">{diaCurto(f.vence)}</td>
            <td class="tres">{#if f.situacao === 'paga'}<span class="etiqueta feito">Paga em {diaCurto(f.em!)}</span>{#if f.como}<small>{f.como}</small>{/if}{:else if f.situacao === 'perdoada'}<span class="etiqueta">Perdoada</span>{:else if d}<span class="etiqueta critico">Atrasada há {plural(d, 'dia', 'dias')}</span>{:else}<span class="etiqueta">A vencer</span>{/if}{#if f.sozinha && f.situacao === 'aberta'}<small>O Stripe cobra</small>{/if}</td>
            <td class="num dois">{reais(f.valor)}</td>
            <td class="acao">{#if f.situacao === 'aberta' && !f.sozinha && posso('cobranca')}<button class="bt" onclick={(e) => (pop = { id: f.id, de: origemDe(e) })}>Recebi</button>{/if}</td>
          </tr>
        {/each}{/snippet}
      </Tabela>
      {:else}<Vazio titulo={busca.trim() ? `Nenhuma clínica com "${busca.trim()}"` : itens.length ? (so === 'atrasadas' ? 'Ninguém atrasado' : 'Todas pagaram') : 'Nada a cobrar neste mês'} texto={itens.length ? '' : 'A clínica entra na cobrança no mês em que fica ativa. Quem ainda está chegando não paga.'} />{/if}
    {/if}
  </div>
  {#if pop && aberta}<PopRecebi f={aberta} hoje={v!.hoje} mes={nomeMes(v!.mes)} de={pop.de} onfecha={() => (pop = null)} onmarca={(m) => void marca(aberta!, m)} {onclinica} />{/if}
{/if}

<style>
  .alto {
    display: grid;
    grid-template-columns: auto minmax(200px, 1fr) auto;
    align-items: center;
    gap: 16px 36px;
    margin-bottom: 18px;
  }
  .mes {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-left: -8px;
  }
  h2 {
    min-width: 170px;
    font-size: 17px;
    font-weight: 600;
    text-align: center;
  }
  .soma b {
    font-size: 21px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .barra {
    display: block;
    height: 6px;
    margin: 6px 0;
    border-radius: 3px;
    background: linear-gradient(var(--cor), var(--cor)) no-repeat 0 / var(--p) 100% var(--linha-forte);
    transition: background-size 420ms var(--curva);
  }
  .meses {
    display: flex;
    align-items: flex-end;
    gap: 6px;
  }
  .meses span {
    display: grid;
    justify-items: center;
    gap: 4px;
    width: 28px;
    color: var(--tinta-3);
    font-size: 12px;
  }
  .meses i {
    width: 18px;
    border-radius: 4px 4px 0 0;
    background: #c9cacb;
    transition: height 320ms var(--curva);
  }
  .meses .vez {
    background: var(--cor);
  }
  .filtros {
    margin-bottom: 12px;
  }
  small {
    margin-left: 8px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  @media (max-width: 900px) {
    .alto {
      grid-template-columns: minmax(0, 1fr);
    }
    .meses {
      display: none;
    }
  }
</style>
