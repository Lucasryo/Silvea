<script lang="ts">
  import { onMount } from 'svelte';
  import { reais } from '../nucleo/dinheiro';
  import { alta } from '../nucleo/tempo';
  import { lista, plural } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { escada, MOVIMENTOS, nomeMes, type Financeiro, type TipoMovimento } from './empresa';
  import Escada from './Escada.svelte';
  import Espera from '../pecas/novas/Espera.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import Meses from './Meses.svelte';

  /** A receita do mês contada como história: com quanto começou, o que entrou, o que se perdeu e onde chegou. Cada número da frase abre quem está por trás dele. */
  type Aba = 'mes' | 'fica' | 'adiante';
  const { aba, onclinica }: { aba: Aba; onclinica: (id: string) => void } = $props();
  const f = new Fonte<Financeiro>(() => '/plataforma/financeiro?meses=12');
  onMount(() => void f.olha());
  let i = $state(-1);
  let pop = $state.raw<{ tipo: TipoMovimento; de: Origem } | null>(null);
  let olhado = $state<TipoMovimento | null>(null);
  const meses = $derived(f.v?.meses ?? []);
  const m = $derived(meses.at(i));
  const este = $derived(m === meses.at(-1));
  const d = $derived(m ? escada(m) : []);
  const ganhou = $derived(d.filter((x) => MOVIMENTOS[x.tipo].soma > 0));
  const perdeu = $derived(d.filter((x) => MOVIMENTOS[x.tipo].soma < 0));
  const abre = (tipo: TipoMovimento, e: Event): void => void (pop = { tipo, de: origemDe(e) });
</script>

{#snippet parte(x: (typeof d)[number], n: number, de: number)}{n ? (n === de - 1 ? ' e ' : ', ') : ''}<button class="trecho" onpointerenter={() => (olhado = x.tipo)} onpointerleave={() => (olhado = null)} onclick={(e) => abre(x.tipo, e)}>{MOVIMENTOS[x.tipo].t.toLowerCase()} {reais(x.valor)}</button>{/snippet}
<Faixa><Abas nome="Receita" opcoes={[{ v: 'mes', t: 'O mês' }, { v: 'fica', t: 'Quem fica' }, { v: 'adiante', t: 'Atraso e previsão' }]} valor={aba} onmuda={(x) => (location.hash = x === 'mes' ? 'receita' : `receita/${x}`)} naFaixa /></Faixa>
<div class="pagina-p tudo">
  <Espera {f} n={7} />
  {#if f.v && aba === 'fica'}{#await import('./QuemFica.svelte') then { default: QuemFica }}<QuemFica v={f.v!} />{/await}
  {:else if f.v && aba === 'adiante'}{#await import('./Adiante.svelte') then { default: Adiante }}<Adiante v={f.v!} />{/await}
  {:else if f.v && m}
    <section class="conta">
      <h2>{alta(nomeMes(m.mes))} começou com {reais(m.comeco)} por mês e {este ? 'está em' : 'terminou com'} <b>{reais(m.fim)}</b>.</h2>
      <p class="diz">{#if ganhou.length}De um lado, {#each ganhou as x, n (x.tipo)}{@render parte(x, n, ganhou.length)}{/each}.{:else}Ninguém entrou nem cresceu.{/if}{' '}{#if perdeu.length}Do outro, {#each perdeu as x, n (x.tipo)}{@render parte(x, n, perdeu.length)}{/each}.{:else}Ninguém saiu nem encolheu.{/if}</p>
    </section>
    {#if d.length}<Escada {m} {olhado} fim={este ? 'Agora' : 'Fim'} onabre={abre} />{/if}
    <Meses {meses} vez={meses.indexOf(m)} onmuda={(n) => (i = n)} />
    <p class="hoje">Hoje {plural(f.v.hoje.clinicas, 'clínica paga', 'clínicas pagam')}, {reais(f.v.hoje.media)} cada uma na média.{#if f.v.hoje.a_receber}{' '}Neste mês ainda faltam <a class="trecho" href="#cobranca">{reais(f.v.hoje.a_receber)}</a>{f.v.hoje.atrasado ? ', e disso ' : '.'}{#if f.v.hoje.atrasado}<a class="trecho" href="#receita/adiante">{reais(f.v.hoje.atrasado)} atrasaram</a>.{/if}{/if}{#if f.v.planos.length}{' '}Vem {lista(f.v.planos.map((p) => `${reais(p.valor)} do plano ${p.plano}`))}.{/if}</p>
  {:else if f.v}<p class="apoio">A conta começa no mês em que a primeira clínica fica ativa.</p>{/if}
</div>
{#if pop && m}{#await import('./PopMovimentos.svelte') then { default: PopMovimentos }}<PopMovimentos mes={m!.mes} tipo={pop!.tipo} total={Math.abs(m![pop!.tipo])} de={pop!.de} onfecha={() => (pop = null)} {onclinica} />{/await}{/if}

<style>
  .tudo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 24px;
    max-width: 1180px;
    padding-top: 26px;
  }
  h2 {
    max-width: 26ch;
    font-size: clamp(24px, 2.8vw, 34px);
    font-weight: 600;
    letter-spacing: -0.032em;
    line-height: 1.16;
  }
  h2 b {
    font-weight: inherit;
    box-shadow: inset 0 -0.3em var(--suave);
  }
  .diz {
    max-width: 74ch;
    margin-top: 12px;
    font-size: 16px;
    line-height: 1.75;
  }
  .diz .trecho,
  .hoje .trecho {
    margin-right: -2px;
  }
  .hoje {
    max-width: 84ch;
    padding-top: 16px;
    border-top: 1px solid var(--linha);
    color: var(--tinta-2);
    line-height: 1.75;
  }
</style>
