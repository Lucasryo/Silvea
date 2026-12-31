<script lang="ts">
  import { onMount } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { agenda } from '../agenda/estado.svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { ia } from '../ia/pede.svelte';
  import { busca } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta } from '../nucleo/tempo';
  import { semAcento } from '../nucleo/texto';
  import Gota from '../pecas/Gota.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Acha from '../pecas/novas/Acha.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { dizMesDaMargem, mesDaMargem, modelos, type MesDaMargem } from './fechado';
  import { compara, dizAntes, antesDe, dizPeriodo, mostra, periodo, periodoDoEndereco } from './leitura';
  import Partes from './Partes.svelte';
  import PopPeriodo from './PopPeriodo.svelte';
  import { AVISOS, previas } from './previas.svelte';
  import type { Modelo, Periodo } from './tipos';

  /** Todos os relatórios que a pessoa pode abrir, cada um já com o número dele e o desenho do período. */
  const posto = $derived(periodoDoEndereco(rota.parametros));
  const p = $derived<Periodo>(posto ?? periodo('mes', sessao.hoje));
  /** Sem período escolhido, a margem mostra o último mês com repasse fechado: no mês corrente ainda não há sobra. */
  let mes = $state.raw<MesDaMargem | null>(null);
  const outro = $derived<Record<string, Periodo>>(!posto && mes ? { margem: mes } : {});
  /** Os que estão na tela, ou quase. Só deles se pede o número. */
  const naTela = new SvelteSet<string>();
  const olho = new IntersectionObserver((l) => l.forEach((e) => naTela[e.isIntersecting ? 'add' : 'delete']((e.target as HTMLElement).dataset.id!)), { rootMargin: '150px 0px' });
  const olha = (el: HTMLElement): (() => void) => {
    olho.observe(el);
    return () => {
      olho.unobserve(el);
      naTela.delete(el.dataset.id!);
    };
  };
  let procura: Promise<unknown> | undefined;
  const renova = (): void => {
    const semMes = !posto && !mes;
    const ids = (f.dado?.itens ?? []).map((m) => m.id).filter((id) => naTela.has(id));
    previas.busca(semMes ? ids.filter((id) => id !== 'margem') : ids, p, outro);
    // Achar o mês da margem são até cinco idas ao servidor: os outros não esperam por ela.
    if (semMes && ids.includes('margem')) procura ??= mesDaMargem(sessao.hoje).then((x) => (mes = x));
  };
  const f = new Fonte(modelos);
  onMount(() => {
    void f.busca();
    if (sessao.tem('ia_numeros')) ia.busca().catch(() => {});
    const para = vigia(AVISOS, (quais) => {
      previas.avisa(quais, renova);
      renova();
    });
    return () => {
      para();
      olho.disconnect();
      previas.para();
    };
  });
  $effect(() => {
    if (f.dado) renova();
  });
  let texto = $state('');
  const comPasta = sessao.tem('pasta_contador') && sessao.pode('VerFinanceiro');
  const achados = $derived.by(() => {
    const t = semAcento(texto).split(/\s+/).filter(Boolean);
    return (f.dado?.itens ?? []).filter((m) => t.every((x) => semAcento(`${m.grupo} ${m.nome} ${m.diz}`).includes(x)));
  });
  /** Duas pilhas com alturas parecidas: cada grupo vai para a mais curta. */
  const pilhas = $derived.by(() => {
    const v: { g: string; v: Modelo[] }[][] = [[], []];
    const alto = [0, 0];
    for (const g of new Set(achados.map((m) => m.grupo))) {
      const x = achados.filter((m) => m.grupo === g);
      const k = alto[0]! <= alto[1]! ? 0 : 1;
      v[k]!.push({ g, v: x });
      alto[k]! += x.length + 1;
    }
    return v;
  });
  const para = (id: string): string => `/relatorios/${id}${id === 'margem' && !posto ? '' : busca({ ...p })}`;
  let pop = $state.raw<{ q: 'quando' | 'pergunta'; de: Origem } | null>(null);
</script>

<Faixa>
  <Partes />
  <span class="cresce"></span>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="acha" onkeydown={(e) => { if (e.key === 'Enter' && achados[0]) { e.preventDefault(); rota.vai(para(achados[0].id)); } }}><Acha nome="Procurar relatório" dica="Faltas, Pix, convênio" bind:valor={texto} /></div>
  {#if sessao.tem('ia_numeros') && ia.pronta}<button class="bt" aria-label="Perguntar" onclick={(e) => (pop = { q: 'pergunta', de: origemDe(e) })}><Gota t={17} /><span class="longo">Perguntar</span></button>{/if}
  <button class="bt" aria-label="Período: {dizPeriodo(p, sessao.hoje)}. Mudar" onclick={(e) => (pop = { q: 'quando', de: origemDe(e) })}>{alta(dizPeriodo(p, sessao.hoje))}<Icone nome="baixo" /></button>
</Faixa>

<div class="pagina">
  {#if comPasta && (!texto || semAcento('pasta do contador contabilidade fechamento').includes(semAcento(texto).trim()))}{#await import('../contador/Cartao.svelte') then { default: Cartao }}<Cartao />{/await}{/if}
  {#if f.dado}
    {#if achados.length}
      <div class="pilhas">
        {#each pilhas as lado, k (k)}
          <div>
            {#each lado as x (x.g)}
              <section class="bandeja" aria-label={x.g}>
                <header><h2>{x.g}</h2></header>
                <ul class="miolo">
                  {#each x.v as m (m.id)}
                    {const y = $derived(previas.de(m.id, outro[m.id] ?? p))}
                    {const diz = $derived(y?.v.valor ? compara(y.v, y.antes).replace(/ (que|a)$/, '') : '')}
                    <!-- Salto grande é melhor lido pelo número de antes. -->
                    {const muda = $derived(diz.endsWith('foi') ? `era ${mostra(y!.v.tipo, y!.antes!.valor)}` : diz)}
                    <li data-id={m.id} {@attach olha}><a href={para(m.id)} {@attach liga}>
                      <span class="nome"><b>{m.nome}</b><small>{m.id === 'margem' && !posto && mes ? dizMesDaMargem(mes, true) : m.diz}</small></span>
                      <span class="desenho" aria-hidden="true">{#each y?.perfil ?? [] as h, i (i)}<i style:--h={Math.max(0.05, h)} style:--i={i}></i>{/each}</span>
                      <span class="quanto">{#if y}<strong class={{ nada: !y.v.valor }}>{mostra(y.v.tipo, y.v.valor)}</strong><small>{y.v.nome}{muda ? `, ${muda}` : ''}</small>{:else}<i class="osso"></i>{/if}</span>
                    </a></li>
                  {/each}
                </ul>
              </section>
            {/each}
          </div>
        {/each}
      </div>
      <p class="miudo">Números {`de ${dizPeriodo(p, sessao.hoje)}`.replace(/^de (est[ae])/, 'd$1').replace('de mês', 'do mês').replace('de últimos', 'dos últimos').replace('de dia', 'do dia').replace('de de', 'de')}, comparados com {dizAntes(antesDe(p)).replace(/^(no|em|de) /, '').replace(/^até/, 'o mês anterior até')}.</p>
    {:else if texto}<Vazio titulo="Nenhum relatório fala disso" texto="Tente outra palavra, como faltas, Pix ou convênio."><button class="bt" onclick={() => (texto = '')}>Ver todos</button></Vazio>
    {:else}<Vazio titulo="Nenhum relatório para o seu cargo" texto="Quem cuida da clínica pode abrir para você em Quem pode o quê." />{/if}
  {:else if f.erro}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt tinta" onclick={f.busca}>Tentar de novo</button></Vazio>
  {:else}<Osso n={8} alto={56} />{/if}
</div>

{#if pop?.q === 'quando'}<PopPeriodo {p} de={pop.de} onescolhe={(n) => rota.vai(`/relatorios/lista${busca({ ...n })}`, true)} onfecha={() => (pop = null)} />
{:else if pop?.q === 'pergunta' && f.dado}
  {#await import('../ia/PopPergunta.svelte') then { default: PopPergunta }}
    <PopPergunta hoje={sessao.hoje} relatorios={f.dado.itens.map(({ id, nome, diz }) => ({ id, nome, diz }))} pessoas={agenda.profissionais.map(({ id, nome }) => ({ id, nome }))} de={pop.de} onfecha={() => (pop = null)}
      onabre={(e, desfez) => {
        const volta = location.pathname + location.search;
        rota.vai(`/relatorios/${e.relatorio}${busca({ de: e.de, ate: e.ate, quem: e.quem })}`);
        avisos.mostra(`Entendi assim: ${e.porque.replace(/\.$/, '')}`, () => { desfez(); rota.vai(volta, true); }, 'Voltar');
      }} />
  {/await}
{/if}

<style>
  .acha {
    flex: 0 1 230px;
    min-width: 110px;
  }
  .acha > :global(*) {
    width: 100%;
  }
  .pilhas {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
    align-items: start;
  }
  .pilhas > div {
    display: grid;
    gap: 16px;
  }
  .pilhas > div:empty {
    display: none;
  }
  .miolo {
    padding: 0;
    overflow: hidden;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  a {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 78px 172px;
    align-items: center;
    gap: 14px;
    min-height: 56px;
    padding: 7px 14px;
    color: var(--tinta);
    transition: background-color 120ms;
  }
  a:hover {
    background: var(--nevoa);
  }
  a:focus-visible {
    outline-offset: -2px;
  }
  .nome,
  .quanto {
    display: grid;
    min-width: 0;
  }
  b,
  strong {
    font-weight: 600;
  }
  small {
    overflow: hidden;
    color: var(--tinta-2);
    font-size: 12.5px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .quanto {
    justify-items: end;
    font-size: inherit;
    letter-spacing: 0;
    line-height: inherit;
  }
  .quanto small {
    max-width: 100%;
    font-weight: 400;
  }
  strong {
    font-size: 15px;
    font-variant-numeric: tabular-nums;
  }
  .nada {
    color: var(--tinta-3);
    font-weight: 500;
  }
  .desenho {
    display: flex;
    align-items: flex-end;
    gap: 2px;
    height: 26px;
  }
  .desenho i {
    flex: 1;
    max-width: 9px;
    height: calc(var(--h) * 100%);
    border-radius: 2px;
    background: color-mix(in srgb, var(--cor) 42%, var(--papel));
    transform-origin: bottom;
    animation: cresce 420ms var(--curva) calc(var(--i) * 18ms) backwards;
    transition: background-color 140ms;
  }
  a:hover .desenho i {
    background: var(--cor);
  }
  @keyframes cresce {
    from {
      transform: scaleY(0);
    }
  }
  .osso {
    width: 76px;
    height: 16px;
    border-radius: 5px;
    background: var(--bandeja);
    animation: surge 300ms 300ms backwards;
  }
  .miudo {
    margin-top: 12px;
  }
  @media (max-width: 1100px) {
    .pilhas {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  @media (max-width: 900px) {
    .acha {
      flex: 1 1 140px;
    }
  }
  @media (max-width: 560px) {
    .longo {
      display: none;
    }
    a {
      grid-template-columns: minmax(0, 1fr) minmax(0, 118px);
      padding-inline: 12px;
    }
    .desenho {
      display: none;
    }
    .quanto {
      justify-items: end;
    }
    .quanto small {
      text-align: right;
      text-wrap: balance;
      white-space: normal;
    }
    .nome small {
      white-space: normal;
    }
  }
</style>
