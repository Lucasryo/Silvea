<script lang="ts">
  import { onMount } from 'svelte';
  import Topo from '../config/Topo.svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { ia } from '../ia/pede.svelte';
  import type { Feito, Situacao } from '../ia/tipos';
  import { busca, le, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaLongo, horaDe, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import Gota from '../pecas/Gota.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  /** Tudo que a IA fez aqui: o que saiu, o que voltou e o que cada pessoa fez com aquilo. Quem cuida liga, põe limite e desliga. */
  const f = new Fonte(async () => {
    const [, l] = await Promise.all([ia.busca(), le<{ itens: Feito[]; cursor: string | null }>('/ia/pedidos')]);
    return l;
  });
  const s = $derived(ia.s);
  const cuida = $derived(sessao.pode('ConfigurarModulos'));
  onMount(() => {
    void f.busca();
    return vigia(['ia'], () => void f.busca());
  });
  let mais = $state.raw<Feito[]>([]);
  let cursor = $state<string | null>(null);
  $effect(() => {
    mais = [];
    cursor = f.dado?.cursor ?? null;
  });
  async function vaiAlem(): Promise<void> {
    try {
      const r = await le<{ itens: Feito[]; cursor: string | null }>(`/ia/pedidos${busca({ cursor })}`);
      mais = [...mais, ...r.itens];
      cursor = r.cursor;
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  const dias = $derived(Object.entries(Object.groupBy([...(f.dado?.itens ?? []), ...mais], (x) => partes(x.criado_em, sessao.fuso).dia)) as [string, Feito[]][]);
  const porCento = $derived(s?.sugeridas ? Math.round((s.aceitas / s.sugeridas) * 100) : null);
  const titulo = $derived(!s?.acordo?.aceita ? 'A IA está desligada aqui' : s.usados ? `A IA ajudou ${plural(s.usados, 'vez', 'vezes')} este mês` : 'A IA está ligada e ainda não trabalhou este mês');
  const custo = (n: number): string => (n ? `US$ ${(n / 1e6).toLocaleString('pt-BR', { minimumFractionDigits: 2, maximumFractionDigits: n < 10_000 ? 4 : 2 })}` : '');
  const FEZ = { organiza: 'Organizou anotações', numeros: 'Achou um relatório' };
  function fim(x: Feito): string {
    if (x.situacao === 'falhou') return x.erro ?? 'Não deu certo';
    if (x.situacao === 'indo') return 'Trabalhando';
    if (x.assunto === 'numeros') return x.aceitos ? 'Abriu' : x.total ? 'Voltou atrás' : 'Não achou';
    if (x.aceitos === null) return `Sugeriu ${plural(x.total, 'linha', 'linhas')}, ninguém usou`;
    return x.aceitos === 0 ? `Sugeriu ${x.total}, desfeito` : `${x.aceitos} de ${plural(x.total, 'linha entrou', 'linhas entraram')}`;
  }

  let pop = $state.raw<{ q: 'liga' | 'teto' | 'desliga'; de: Origem } | null>(null);
  let teto = $state(1000);
  const abre = (q: 'liga' | 'teto' | 'desliga') => (e: MouseEvent): void => {
    teto = s?.teto ?? 1000;
    pop = { q, de: origemDe(e) };
  };
  async function acorda(aceita: boolean, pin: string): Promise<void> {
    ia.s = await pede<Situacao>('PUT', '/ia/acordo', { aceita, teto, pin });
  }
</script>

<div class="pagina">
  <Topo {titulo} sub={s?.acordo?.aceita ? (porCento === null ? 'Ela sugere, a pessoa escolhe. Aqui fica tudo que foi pedido.' : `${porCento}% das linhas que ela sugeriu entraram. O resto as pessoas recusaram.`) : 'Ela sugere, a pessoa escolhe, e nada entra sozinho.'} />
  {#if s}
    <div class="cartoes">
      {#if !s.cabeca}
        <section class="cartao sobe"><Icone nome="semrede" t={22} /><div class="cresce"><b>Este servidor ainda não tem IA</b><small>Quem instala o sistema põe a chave do fornecedor. Até lá, os botões não aparecem para ninguém.</small></div></section>
      {/if}
      <section class={['cartao sobe acordo', { on: s.acordo?.aceita }]} style:--i={1}>
        <Gota t={30} />
        <div class="cresce">
          <b>{s.acordo?.aceita ? 'Ligada' : 'Desligada'}</b>
          <small>{s.acordo ? `Por ${s.acordo.por}, ${diaLongo(partes(s.acordo.quando, sessao.fuso).dia)}` : 'Ninguém decidiu ainda'}</small>
        </div>
        {#if cuida}{#if s.acordo?.aceita}<button class="bt solto" onclick={abre('desliga')}>Desligar</button>{:else}<button class="bt tinta" disabled={!s.cabeca} onclick={abre('liga')}>Ligar</button>{/if}{/if}
      </section>
      {#if s.acordo?.aceita}
        <section class="cartao sobe" style:--i={2}>
          <div class="cresce">
            <b>{s.usados} de {s.teto.toLocaleString('pt-BR')} usos no mês</b>
            <div class="tubo" role="img" aria-label="{Math.round((s.usados / Math.max(1, s.teto)) * 100)}% do limite"><i class={{ cheio: s.usados >= s.teto * 0.9 }} style:--v="{Math.min(100, (s.usados / Math.max(1, s.teto)) * 100)}%"></i></div>
            {#if s.custo}<small>{custo(s.custo)} até agora</small>{/if}
          </div>
          {#if cuida}<button class="bt solto" onclick={abre('teto')}>Mudar</button>{/if}
        </section>
      {/if}
      <section class="cartao sobe" style:--i={3}><Icone nome={s.ouvido ? 'escudo' : 'semrede'} t={22} /><div class="cresce"><b>{s.ouvido ? 'Pronta para ouvir consultas' : 'Ainda não ouve consultas'}</b><small>{s.ouvido ? 'O som vira texto no nosso servidor e some na hora. Só com o sim do paciente.' : 'Falta o servidor que transforma som em texto.'}</small></div></section>
    </div>
  {/if}

  {#each dias as [dia, itens] (dia)}
    <section class="dia">
      <h2>{dia === sessao.hoje ? 'Hoje' : alta(diaLongo(dia))}</h2>
      <ul class="cartao">
        {#each itens as x, i (x.id)}
          <li class="sobe" style:--i={Math.min(i, 8)}>
            <time>{horaDe(x.criado_em, sessao.fuso)}</time>
            <span class="cresce"><b>{FEZ[x.assunto]}</b> <span class="apoio">para {x.quem}</span><small>Saiu daqui: {x.saiu.join(', ')}.</small></span>
            <span class={['fim', { ruim: x.situacao === 'falhou' }]}>{fim(x)}<small>{[x.demorou_ms === null ? '' : `${(x.demorou_ms / 1000).toLocaleString('pt-BR', { maximumFractionDigits: 1 })} s`, cuida ? custo(x.custo) : ''].filter(Boolean).join(', ')}</small></span>
          </li>
        {/each}
      </ul>
    </section>
  {:else}
    {#if f.erro}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt tinta" onclick={f.busca}>Tentar de novo</button></Vazio>
    {:else if f.dado && s?.acordo?.aceita}<Vazio titulo="Nada por enquanto" texto="Quando alguém pedir ajuda no atendimento ou nos relatórios, cada pedido aparece aqui.">{#if cuida}<button class="bt" onclick={() => rota.vai('/modulos')}>Escolher quem usa</button>{/if}</Vazio>{/if}
  {/each}
  {#if cursor}<button class="bt mais" onclick={() => void vaiAlem()}>Mostrar mais</button>{/if}
</div>

{#snippet limite()}
  <label class="campo"><span>Usos por mês, no máximo</span><input class="entrada" type="number" min="0" max="1000000" step="100" inputmode="numeric" bind:value={teto} /></label>
{/snippet}

{#if pop}
  {#key pop}
    <!-- svelte-ignore state_referenced_locally -->
    {const x = pop}
    {const some = (): void => void (pop === x && (pop = null))}
    {#if x.q === 'liga'}
      <Pop titulo="O que muda ao ligar" de={x.de} largura={460} onfecha={some}>
        {#snippet children(fecha)}
          <div class="pilha">
            <div class="lados">
              <div class="sobe"><b>Sai daqui</b><p>As anotações que a pessoa mandar organizar, a idade do paciente e as perguntas sobre relatórios.</p></div>
              <div class="sobe fica" style:--i={1}><b>Fica aqui</b><p>Nome, documento, telefone, e-mail, som da consulta e os números da clínica.</p></div>
            </div>
            <p class="apoio">O fornecedor da IA pode guardar o que recebe por até 30 dias, por segurança. Fale com quem cuida dos dados da clínica antes de ligar.</p>
            {@render limite()}
            <Pin acao="Ligar a IA" onassina={async (pin) => { await acorda(true, pin); fecha(); festa.mostra('A IA está ligada', 'Agora escolha em Módulos quem usa'); }} />
          </div>
        {/snippet}
      </Pop>
    {:else if x.q === 'teto'}
      <Pop titulo="Limite do mês" sub="Chegou no limite, ela para até o mês virar." de={x.de} largura={340} onfecha={some}>
        {#snippet children(fecha)}<div class="pilha">{@render limite()}<Pin acao="Guardar" onassina={async (pin) => { await acorda(true, pin); fecha(); avisos.mostra('Limite guardado'); }} /></div>{/snippet}
      </Pop>
    {:else}
      <Pop titulo="Desligar a IA" sub="Os botões somem na hora. O que já entrou nas fichas fica, e este histórico também." de={x.de} largura={360} onfecha={some}>
        {#snippet children(fecha)}<Pin acao="Desligar" foco onassina={async (pin) => { await acorda(false, pin); fecha(); avisos.mostra('A IA está desligada'); }} />{/snippet}
      </Pop>
    {/if}
  {/key}
{/if}

<style>
  .pagina {
    display: grid;
    gap: 20px;
    align-content: start;
    grid-template-columns: minmax(0, 1fr);
  }
  .cartoes {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 300px), 1fr));
    gap: 12px;
  }
  .cartoes .cartao {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 88px;
    padding: 14px 18px;
  }
  .acordo.on {
    border-color: var(--ambar);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    margin-top: 2px;
    font-size: 12.5px;
    line-height: 1.4;
    color: var(--tinta-2);
  }
  .tubo {
    height: 10px;
    margin: 9px 0 6px;
    border-radius: 999px;
    background: var(--nevoa);
    overflow: hidden;
  }
  .tubo i {
    display: block;
    width: max(10px, var(--v));
    height: 100%;
    border-radius: 999px;
    background: var(--ambar);
    transition: width 600ms var(--curva);
  }
  .tubo .cheio {
    background: var(--atencao);
  }
  .dia h2 {
    margin-bottom: 8px;
    font-size: 15px;
  }
  ul {
    margin: 0;
    padding: 4px 20px;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 12px 0;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  time {
    font-variant-numeric: tabular-nums;
    color: var(--tinta-2);
  }
  .cresce {
    min-width: 0;
  }
  .fim {
    text-align: right;
    font-size: 14px;
  }
  .ruim {
    color: var(--atencao);
  }
  .mais {
    justify-self: center;
  }
  .lados {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .lados > div {
    padding: 14px 16px;
    border-radius: var(--r-g);
    background: var(--atencao-suave);
    font-size: 13px;
    line-height: 1.45;
  }
  .lados .fica {
    background: var(--feito-suave);
  }
  @media (max-width: 760px) {
    li {
      flex-wrap: wrap;
      gap: 4px 12px;
    }
    .fim {
      width: 100%;
      padding-left: 52px;
      text-align: left;
    }
    .fim small {
      display: inline;
      margin-left: 8px;
    }
  }
</style>
