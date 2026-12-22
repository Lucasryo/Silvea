<script lang="ts">
  import { onMount } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { busca, le } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import { avisos } from '../nucleo/avisos.svelte';
  import { ia } from '../ia/pede.svelte';
  import Gota from '../pecas/Gota.svelte';
  import type { Lista } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { antesDe, cabe, cabeca, contra, dizAntes, dizPeriodo, mostra, periodo, principal } from './leitura';
  import PopEscolhe from './PopEscolhe.svelte';
  import PopPeriodo from './PopPeriodo.svelte';
  import TabelaViva from './Tabela.svelte';
  import type { Modelo, Periodo, Relatorio } from './tipos';

  /** A pergunta é uma frase, e cada pedaço sublinhado se troca com um toque. O endereço guarda tudo: dá para mandar para alguém. */
  const q = (k: string): string | null => rota.parametros.get(k);
  const ehDia = (t: string | null): t is string => /^\d{4}-\d\d-\d\d$/.test(t ?? '');
  const pedido = $derived<Periodo>({ de: q('de') ?? '', ate: q('ate') ?? '' });
  const p = $derived<Periodo>(ehDia(pedido.de) && ehDia(pedido.ate) && cabe(pedido) ? pedido : periodo('mes', sessao.hoje));
  const quem = $derived(q('quem') ?? '');
  const lista = new Fonte(() => le<Lista<Modelo>>('/relatorios'));
  const modelos = $derived(lista.dado?.itens ?? []);
  const m = $derived(modelos.find((x) => x.id === rota.pedacos[1]) ?? modelos[0]);
  const chama = (x: Periodo, mais: Record<string, string> = {}): string => `/relatorios/${m!.id}${busca({ ...x, profissional_id: m!.por_profissional ? quem : '', ...mais })}`;
  const f = new Fonte(async () => (m ? { p, r: await le<Relatorio>(chama(p)) } : null));
  /** O mesmo pedaço de antes chega depois, sem segurar a tela. Se falhar, a tela só não compara. */
  const a = new Fonte(async () => (m ? { id: m.id, p: antesDe(p), r: await le<Relatorio>(chama(antesDe(p))) } : null));
  onMount(() => {
    void lista.busca();
    if (sessao.tem('ia_numeros')) ia.busca().catch(() => {});
    return vigia(['caixa', 'producao', 'orcamento', 'opiniao', 'estoque'], () => m && void f.busca());
  });
  $effect(() => {
    void [m?.id, p.de, p.ate, quem];
    if (!m) return;
    void f.busca().then(() => f.dado?.r.total && a.busca());
  });
  const r = $derived(f.dado?.r ?? null);
  const antes = $derived(a.dado && r && a.dado.id === r.id && a.dado.p.de === antesDe({ de: r.de, ate: r.ate }).de ? a.dado : null);
  const i = $derived(r ? principal(r) : -1);
  const muda = $derived(r && antes?.r.total && i >= 0 ? contra(r.colunas[i]!.tipo, r.total?.[i] ?? null, antes.r.total[i] ?? null) : '');
  const vai = (id: string, x: Periodo, k: string): void => rota.vai(`/relatorios/${id}${busca({ de: x.de, ate: x.ate, quem: k })}`, true);
  const nomeDe = $derived(agenda.profissionais.find((x) => x.id === quem)?.nome);
  type Aberto = { q: 'qual' | 'quando' | 'quem' | 'leva' | 'como' | 'pergunta'; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  const abre = (x: Aberto['q']) => (e: MouseEvent): void => void (pop = { q: x, de: origemDe(e) });
  const some = (x: Aberto): void => void (pop === x && (pop = null));
</script>

{#if m}
  <header class="linha larga quebra">
    <h1 class="cresce">
      <button class="trecho" onclick={abre('qual')}>{m.nome}</button>, <button class="trecho" onclick={abre('quando')}>{dizPeriodo(p, sessao.hoje)}</button>{#if m.por_profissional && agenda.profissionais.length > 1}, <button class="trecho" onclick={abre('quem')}>{nomeDe ? `só ${nomeDe}` : 'toda a equipe'}</button>{/if}
    </h1>
    <div class="linha sem-papel">
      {#if sessao.tem('ia_numeros') && ia.pronta}<button class="bt" onclick={abre('pergunta')}><Gota t={18} />Perguntar</button>{/if}
      <button class="bt" disabled={!r?.linhas.length} onclick={abre('leva')}><Icone nome="baixa" t={18} />Levar</button>
    </div>
  </header>
  <p class="papel so-papel">{sessao.clinica?.nome}. De {diaCheio(p.de)} a {diaCheio(p.ate)}. Impresso por {sessao.eu?.usuario.nome} em {diaCheio(sessao.hoje)}.</p>

  {#if r}
    <div class={['corpo', { indo: f.indo }]}>
      {#if r.linhas.length}
        <div class="linha quebra larga fato">
          <p>
            {#if i >= 0}<strong>{mostra(r.colunas[i]!.tipo, r.total?.[i] ?? null)}</strong> <span class="apoio">{cabeca(r.colunas[i]!).toLowerCase()}{muda && antes ? `, ${muda} ${dizAntes(antes.p)}` : ''}</span>
            {:else}<strong>{r.linhas.length}{r.cortada ? ' ou mais' : ''}</strong> <span class="apoio">{r.linhas.length === 1 ? 'linha' : 'linhas'}</span>{/if}
          </p>
          {#if r.definicoes.length}<button class="bt solto sem-papel" onclick={abre('como')}><Icone nome="duvida" t={18} />Como contamos</button>{/if}
        </div>
        {#key r.id}<TabelaViva t={r} antes={antes?.r ?? null} />{/key}
        {#if r.cortada}<p class="corte linha"><Icone nome="alerta" t={18} />Aqui aparecem as primeiras 500 linhas, e a soma é só delas. A planilha leva até 20 mil.</p>
        {:else if antes && i >= 0}<p class="miudo sem-papel">O traço escuro é o valor {dizAntes(antes.p)}. Toque no nome de uma coluna para ordenar por ela.</p>{/if}
      {:else}
        <Vazio titulo="Nada {dizPeriodo(p, sessao.hoje)}" texto={m.diz}><button class="bt" onclick={() => vai(m.id, periodo('noventa', sessao.hoje), quem)}>Ver os últimos 90 dias</button></Vazio>
      {/if}
    </div>
  {:else if f.erro}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt tinta" onclick={f.busca}>Tentar de novo</button></Vazio>{/if}
{:else if lista.erro}<Vazio titulo="Não deu para buscar" texto={lista.erro}><button class="bt tinta" onclick={lista.busca}>Tentar de novo</button></Vazio>
{:else if lista.dado}<Vazio titulo="Nenhum relatório para o seu cargo" texto="Quem cuida da clínica pode abrir para você em Quem pode o quê." />{/if}

{#if pop && m}
  {#key pop}
    <!-- svelte-ignore state_referenced_locally -->
    {const x = pop}
    {#if x.q === 'qual'}<PopEscolhe itens={modelos} atual={m.id} de={x.de} onescolhe={(id) => vai(id, p, quem)} onfecha={() => some(x)} />
    {:else if x.q === 'quando'}<PopPeriodo {p} de={x.de} onescolhe={(n) => vai(m.id, n, quem)} onfecha={() => some(x)} />
    {:else if x.q === 'quem'}
      <Pop titulo="De quem?" largura={300} de={x.de} onfecha={() => some(x)}>{#snippet children(fecha)}<div class="lista">{#each [{ id: '', nome: 'Toda a equipe' }, ...agenda.profissionais] as k (k.id)}<button aria-pressed={k.id === quem} onclick={() => { vai(m.id, p, k.id); fecha(); }}>{k.nome}{#if k.id === quem}<Icone nome="certo" t={18} />{/if}</button>{/each}</div>{/snippet}</Pop>
    {:else if x.q === 'pergunta'}
      {#await import('../ia/PopPergunta.svelte') then { default: PopPergunta }}
        <PopPergunta hoje={sessao.hoje} relatorios={modelos.map(({ id, nome, diz }) => ({ id, nome, diz }))} pessoas={agenda.profissionais.map(({ id, nome }) => ({ id, nome }))} de={x.de} onfecha={() => some(x)}
          onabre={(e, desfez) => {
            const volta = location.pathname + location.search;
            vai(e.relatorio, e, e.quem ?? '');
            avisos.mostra(`Entendi assim: ${e.porque.replace(/\.$/, '')}`, () => { desfez(); rota.vai(volta, true); }, 'Voltar');
          }} />
      {/await}
    {:else if x.q === 'como' && r}
      <Pop titulo="Como contamos" de={x.de} onfecha={() => some(x)}>{#snippet children()}<ul class="como">{#each r.definicoes as d (d)}<li>{d}</li>{/each}</ul>{/snippet}</Pop>
    {:else if x.q === 'leva' && r}
      <Pop titulo="Levar este relatório" sub={plural(r.linhas.length, 'linha', 'linhas')} largura={340} de={x.de} onfecha={() => some(x)}>
        {#snippet children(fecha)}
          <div class="lista">
            <a href="/api/v1{chama(p, { formato: 'xlsx' })}" download onclick={() => fecha()}><span class="cresce"><b>Planilha</b><small>Excel, com soma e formato de cada coluna</small></span><Icone nome="baixa" t={18} /></a>
            <a href="/api/v1{chama(p, { formato: 'csv' })}" download onclick={() => fecha()}><span class="cresce"><b>CSV</b><small>Para outro sistema ler</small></span><Icone nome="baixa" t={18} /></a>
            <button onclick={() => { fecha(); setTimeout(print, 200); }}><span class="cresce"><b>Papel ou PDF</b><small>Abre a impressão deste computador</small></span><Icone nome="papel" t={18} /></button>
          </div>
          <p class="miudo">Lista com nome de paciente fica no histórico: quem levou, qual e quando.</p>
        {/snippet}
      </Pop>
    {/if}
  {/key}
{/if}

<style>
  h1 {
    min-width: min(420px, 100%);
    line-height: 1.35;
  }
  h1 .trecho {
    text-decoration-thickness: 2px;
    text-underline-offset: 7px;
  }
  .corpo {
    display: grid;
    gap: 14px;
    grid-template-columns: minmax(0, 1fr);
    transition: opacity 180ms;
  }
  .indo {
    opacity: 0.55;
  }
  strong {
    font-size: 23px;
    font-weight: 600;
    letter-spacing: -0.03em;
  }
  .fato .apoio {
    font-size: 14px;
  }
  .corte {
    padding: 12px 16px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 13px;
  }
  .so-papel {
    display: none;
  }
  .lista {
    display: grid;
    gap: 2px;
    margin: 0 -10px 12px;
  }
  .lista button,
  .lista a {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    min-height: var(--alvo);
    padding: 8px 10px;
    border-radius: var(--r);
    font-weight: 500;
  }
  .lista :is(button, a):hover,
  .lista [aria-pressed='true'] {
    background: var(--nevoa);
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 12.5px;
    font-weight: 400;
    color: var(--tinta-2);
  }
  .como {
    display: grid;
    gap: 10px;
  }
  @media (max-width: 760px) {
    h1 {
      font-size: 19px;
    }
  }
  @media print {
    .so-papel {
      display: block;
      font-size: 11px;
    }
    h1 {
      font-size: 16px;
    }
    h1 .trecho {
      color: inherit;
      text-decoration: none;
      padding: 0;
    }
    strong {
      font-size: 15px;
    }
  }
</style>
