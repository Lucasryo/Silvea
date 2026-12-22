<script lang="ts">
  import type { Plano, RegistroPlataforma } from '../gestao/tipos';
  import { busca as comBusca, le, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { alta, diaFalado, horaDe, partes, somaDias } from '../nucleo/tempo';
  import type { Id, Lista } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Acha from '../pecas/novas/Acha.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { comCasa, exporta, filtroDe, lugar, milhar } from './console';
  import { conta, FUSO } from './dados';

  /**
   * Tudo o que a equipe fez, numa corrente: cada linha leva o resumo da anterior, e mexer em uma quebra dali em
   * diante. Conferir refaz a conta desde a primeira linha, e a luz desce pela corrente enquanto confere.
   */
  type Linha = RegistroPlataforma & { n: number; elo: string; origem: string | null; aparelho: string | null };
  const { planos, qual }: { planos: Plano[]; qual: string | null } = $props();
  const f = $derived(filtroDe(qual));
  let v = $state.raw<Linha[] | null>(null);
  let cursor = $state<string | number | null>(null);
  let gente = $state.raw<{ id: Id; nome: string }[]>([]);
  let casas = $state.raw<Map<Id, string>>(new Map());
  let erro = $state('');
  let indo = $state(false);
  let texto = $state('');
  let aberto = $state<Id | null>(null);
  let pop = $state.raw<Origem | null>(null);
  let conferiu = $state.raw<{ total: number; quebrou: number | null; selo: string } | null>(null);
  let conferindo = $state(false);
  let pedido = 0;
  const hoje = partes(Date.now(), FUSO).dia;
  const vai = (m: Record<string, string | null>): void => void (location.hash = lugar('auditoria', { ...f, ...m }));
  async function busca(mais = false): Promise<void> {
    const n = ++pedido;
    indo = true;
    try {
      const r = await le<Lista<Linha>>(`/plataforma/historico${comBusca({ ...f, ...(mais && { cursor }) })}`);
      if (n !== pedido) return;
      v = mais ? [...v!, ...r.itens] : r.itens;
      for (const l of r.itens) if (l.clinica) casas = new Map(casas).set(l.clinica.id, l.clinica.nome);
      cursor = r.cursor ?? null;
      erro = '';
    } catch (e) {
      if (n === pedido) erro = recado(e);
    }
    indo = false;
  }
  $effect(() => {
    void qual;
    texto = f.busca ?? '';
    void busca();
  });
  $effect(() => void le<{ itens: typeof gente }>('/plataforma/equipe').then((r) => (gente = r.itens), () => {}));
  $effect(() => {
    const t = texto.trim();
    if (t === (f.busca ?? '')) return;
    const x = setTimeout(() => vai({ busca: t || null }), 350);
    return () => clearTimeout(x);
  });
  async function confere(): Promise<void> {
    conferindo = true;
    conferiu = null;
    try {
      const [r] = await Promise.all([le<NonNullable<typeof conferiu>>('/plataforma/historico/conferir'), new Promise((ok) => setTimeout(ok, 900))]);
      conferiu = r;
    } catch (e) {
      avisos.ruim(recado(e));
    }
    conferindo = false;
  }
  const ASSUNTOS = [{ v: '', t: 'Tudo' }, { v: 'clientes', t: 'Clínicas' }, { v: 'recursos', t: 'Recursos' }, { v: 'cobranca', t: 'Cobrança' }, { v: 'operacao', t: 'Operação' }, { v: 'equipe', t: 'Equipe' }, { v: 'acesso', t: 'Entradas' }, { v: 'saida', t: 'O que saiu' }];
  const periodos = [{ v: '', t: 'Sempre' }, { v: hoje, t: 'Hoje' }, { v: somaDias(hoje, -6), t: '7 dias' }, { v: somaDias(hoje, -29), t: '30 dias' }];
  const dia = (r: Linha): string => partes(r.quando, FUSO).dia;
  async function leva(): Promise<void> {
    try {
      await exporta('auditoria', f);
      avisos.mostra('Planilha baixada. Ficou escrito que você levou.');
      void busca();
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  const filtrado = $derived(Object.keys(f).length > 0);
</script>

<Faixa>
  <Acha nome="Procurar na auditoria" dica="Nome, clínica ou texto" bind:valor={texto} />
  <button class={['pilula', { sim: f.quem }]} aria-pressed={!!f.quem} onclick={(e) => (f.quem ? vai({ quem: null }) : (pop = origemDe(e)))}>{f.quem ? `${gente.find((g) => g.id === f.quem)?.nome ?? 'Uma pessoa'} ×` : 'Quem fez'}</button>
  {#if f.clinica_id}<button class="pilula" aria-pressed="true" onclick={() => vai({ clinica_id: null })}>{casas.get(f.clinica_id) ?? 'Uma clínica'} ×</button>{/if}
  <span class="cresce"></span>
  <button class="bt" disabled={conferindo} onclick={confere}>{conferindo ? 'Conferindo' : 'Conferir a corrente'}</button>
  <button class="bt" onclick={leva}>Baixar planilha</button>
</Faixa>
<div class="pagina-p">
  <div class="linha quebra filtros">{#each ASSUNTOS as a (a.v)}<button class="pilula" aria-pressed={(f.assunto ?? '') === a.v} onclick={() => vai({ assunto: a.v || null })}>{a.t}</button>{/each}<span class="cresce"></span><Segmento nome="Desde quando" opcoes={periodos} valor={f.de ?? ''} onmuda={(d) => vai({ de: d || null, ate: null })} /></div>
  {#if conferiu}<div class={['selo sobe', { mal: conferiu.quebrou !== null }]} role="status"><span class="cresce"><b>{conferiu.quebrou === null ? `Íntegra: ${milhar(conferiu.total)} linhas, e nenhuma foi mexida.` : `A linha ${conferiu.quebrou} não confere. Alguém mexeu no banco por fora.`}</b><small>Selo de agora: {conferiu.selo.slice(0, 16)}. Guarde fora daqui: se um dia ele não aparecer mais na corrente, apagaram o fim dela.</small></span><button class="bt solto" onclick={() => navigator.clipboard.writeText(conferiu!.selo).then(() => avisos.mostra('Selo copiado.'), () => avisos.ruim('O navegador não deixou copiar.'))}>Copiar o selo</button></div>{/if}
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => busca()}>Tentar de novo</button></p>{/if}
  {#if !v}{#if !erro}<Osso n={8} />{/if}
  {:else if !v.length}<Vazio titulo={filtrado ? 'Nada com esse filtro' : 'Nada feito ainda'} texto={filtrado ? '' : 'Criar, suspender, trocar plano e entrar no painel aparecem aqui.'}>{#if filtrado}<button class="bt" onclick={() => (location.hash = 'auditoria')}>Ver tudo</button>{/if}</Vazio>
  {:else}<ol class={['corrente', { conferindo, certa: conferiu?.quebrou === null }]}>{#each v as r, i (r.id)}
      {#if i === 0 || dia(r) !== dia(v[i - 1]!)}<li class="dia">{alta(diaFalado(dia(r), hoje))}</li>{/if}
      <li class={{ sim: aberto === r.id, quebrada: conferiu?.quebrou === r.n }} style:--i={Math.min(i, 24)}><button class="lin" aria-expanded={aberto === r.id} onclick={() => (aberto = aberto === r.id ? null : r.id)}><time>{horaDe(r.quando, FUSO)}</time><i class="elo" aria-hidden="true"></i><span class="cresce"><b>{r.quem ?? 'O servidor'}</b> {comCasa(conta(r, planos), r.clinica?.nome)}</span><small>{r.n}</small></button>
        {#if aberto === r.id}<dl class="sobe"><div><dt>Linha</dt><dd>{r.n}, elo {r.elo}</dd></div>{#if r.origem}<div><dt>Rede</dt><dd>{r.origem}</dd></div>{/if}{#if r.aparelho}<div><dt>Aparelho</dt><dd>{r.aparelho}</dd></div>{/if}{#if r.clinica}<div><dt>Clínica</dt><dd><button class="trecho" onclick={() => vai({ clinica_id: r.clinica!.id })}>Ver tudo de {r.clinica.nome}</button></dd></div>{/if}{#if r.detalhe && Object.keys(r.detalhe).length}<div class="cheia"><dt>O que ficou escrito</dt><dd><pre>{JSON.stringify(r.detalhe, null, 2)}</pre></dd></div>{/if}</dl>{/if}
      </li>{/each}</ol>
    {#if cursor}<button class="bt mais" disabled={indo} onclick={() => busca(true)}>Ver mais cedo</button>{/if}{/if}
</div>
{#if pop}<Pop titulo="Quem fez" de={pop} largura={280} onfecha={() => (pop = null)}>{#snippet children(fecha)}<ul class="gente">{#each gente as g (g.id)}<li><button onclick={() => { vai({ quem: g.id }); fecha(); }}>{g.nome}</button></li>{/each}</ul>{/snippet}</Pop>{/if}

<style>
  .filtros {
    margin-bottom: 16px;
    gap: 7px;
  }
  .selo {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 12px;
    margin-bottom: 16px;
    padding: 14px 16px;
    border-radius: var(--r-g);
    background: var(--suave);
  }
  .selo.mal {
    background: var(--critico-suave);
    color: var(--critico);
  }
  .selo .cresce {
    min-width: min(100%, 300px);
  }
  b {
    font-weight: 600;
  }
  .selo b,
  .selo small {
    display: block;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .dia {
    padding: 18px 0 6px 72px;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 600;
  }
  .dia:first-child {
    padding-top: 4px;
  }
  .corrente {
    --elo: 64px;
  }
  .corrente > li {
    position: relative;
  }
  /* A corrente segue sem furo, mesmo com a linha aberta ou o dia virando. */
  .corrente > li:not(:last-child, .dia:first-child)::after {
    content: '';
    position: absolute;
    top: 27px;
    bottom: -13px;
    left: calc(var(--elo) - 1px);
    width: 1.8px;
    background: var(--linha-forte);
  }
  .corrente > .dia:not(:first-child)::after {
    top: 13px;
  }
  .lin {
    display: grid;
    grid-template-columns: 44px 14px minmax(0, 1fr) auto;
    align-items: baseline;
    gap: 14px;
    width: 100%;
    min-height: var(--alvo-g);
    padding: 9px 12px 9px 0;
    border-radius: var(--r);
  }
  .lin:hover {
    background: var(--nevoa);
  }
  time {
    color: var(--tinta-2);
    font-size: 13px;
    text-align: right;
  }
  .lin > small {
    color: var(--tinta-3);
  }
  /* O elo: um anel que encosta no de cima e no de baixo. */
  .elo {
    align-self: stretch;
    position: relative;
  }
  .elo::before {
    content: '';
    position: absolute;
    top: 3px;
    left: 2px;
    width: 9px;
    height: 13px;
    border: 1.8px solid var(--tinta-3);
    border-radius: 6px;
    transition: border-color 300ms;
  }
  .certa .elo::before {
    border-color: var(--cor-funda);
  }
  .conferindo .elo::before {
    animation: passa 700ms calc(var(--i) * 45ms) ease-in-out infinite alternate;
  }
  @keyframes passa {
    to {
      border-color: var(--cor);
      background: var(--cor);
    }
  }
  .quebrada {
    background: var(--critico-suave);
    border-radius: var(--r);
  }
  .quebrada .elo::before {
    border-color: var(--critico);
    border-bottom-color: transparent;
  }
  dl {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
    gap: 12px 20px;
    margin: 0 0 12px 86px;
    padding: 14px 16px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  dt {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .cheia {
    grid-column: 1 / -1;
  }
  pre {
    margin: 4px 0 0;
    font: inherit;
    font-size: 13px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .gente {
    margin: 0 -8px;
  }
  .gente button {
    width: 100%;
    min-height: var(--alvo);
    padding: 4px 8px;
    border-radius: var(--r-p);
  }
  .gente button:hover {
    background: var(--nevoa);
  }
  .mais {
    margin-top: 14px;
  }
  @media (max-width: 760px) {
    .filtros {
      flex-wrap: nowrap;
      overflow-x: auto;
      margin-inline: -16px;
      padding: 2px 16px;
    }
    .filtros > :global(*) {
      flex: none;
    }
    .corrente {
      --elo: 58px;
    }
    .lin {
      gap: 8px;
    }
    .dia {
      padding-left: 74px;
    }
    dl {
      margin-left: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .conferindo .elo::before {
      animation: none;
    }
  }
</style>
