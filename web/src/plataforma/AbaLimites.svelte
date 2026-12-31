<script lang="ts">
  import { onMount } from 'svelte';
  import type { ClinicaDaPlataforma } from '../gestao/tipos';
  import { LIMITES, parte, quanto, so, type IdLimite } from '../ligacoes/limites';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { diaCheio, partes, somaDias } from '../nucleo/tempo';
  import type { Dia } from '../nucleo/tipos';
  import Data from '../pecas/novas/Data.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { FUSO } from './dados';
  import type { LimiteDaCasa } from './empresa';
  import Espera from '../pecas/novas/Espera.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { posso } from './posso.svelte';

  /** Quanto ela usa do plano e o que foi combinado só com ela, por quanto tempo e por quê. */
  const { c, onmexeu, pessoas_ja = false }: { c: ClinicaDaPlataforma; onmexeu: () => void; /** Chega com uma pessoa a mais já escrita. */ pessoas_ja?: boolean } = $props();
  type Combinado = NonNullable<LimiteDaCasa['excecao']>;
  const f = new Fonte<{ versao: number; itens: LimiteDaCasa[] }>(() => `/plataforma/clinicas/${c.id}/limites`);
  onMount(async () => {
    await f.olha();
    const x = f.v?.itens.find((i) => i.id === 'pessoas');
    if (!pessoas_ja || !x) return;
    abre(x);
    if (x.teto !== null) teto = String(Math.max(x.teto, x.usado) + 1);
  });
  const manda = $derived(posso('clientes', 'cobranca'));
  /** O campo que se abre leva o foco: o botão que o abriu some, e quem usa o teclado ficaria sem lugar. */
  const foca = (n: HTMLElement): void => n.focus();
  const hoje = partes(Date.now(), FUSO).dia;
  let mexe = $state<IdLimite | null>(null);
  let teto = $state('');
  let prazo = $state<'tempo' | 'sempre'>('tempo');
  let ate = $state<Dia>(somaDias(hoje, 30));
  let motivo = $state('');
  let indo = $state(false);
  function abre(x: LimiteDaCasa): void {
    mexe = x.id;
    teto = x.excecao ? (x.excecao.teto === null ? '' : String(x.excecao.teto)) : String(x.teto ?? '');
    prazo = x.excecao && !x.excecao.ate ? 'sempre' : 'tempo';
    ate = x.excecao?.ate ?? somaDias(hoje, 30);
    motivo = x.excecao?.motivo ?? '';
  }
  async function guarda(x: LimiteDaCasa, e: Combinado | null, volta = true): Promise<void> {
    const antes = x.excecao;
    indo = true;
    try {
      f.v = await pede<NonNullable<typeof f.v>>('PUT', `/plataforma/clinicas/${c.id}/limites`, { versao: f.v!.versao, limites: { [x.id]: e } }, { repete: false });
      mexe = null;
      if (x.id === 'pessoas') onmexeu();
      const n = f.v.itens.find((i) => i.id === x.id) ?? x;
      avisos.mostra(e ? `${LIMITES[x.id].t}: ${e.teto === null ? 'sem limite' : quanto(x.id, e.teto)}${e.ate ? ` até ${diaCheio(e.ate)}` : ''}.` : `${LIMITES[x.id].t}: volta a valer o plano.`, volta ? () => void guarda(n, antes, false) : undefined);
    } catch (er) {
      avisos.ruim(recado(er));
      if (ehErro(er, 'versao_antiga')) await f.olha();
    }
    indo = false;
  }
  function manda_um(e: SubmitEvent, x: LimiteDaCasa): void {
    e.preventDefault();
    const n = teto.trim() ? Number(teto.replace(/\./g, '')) : null;
    if (n !== null && (!Number.isInteger(n) || n < 0)) return void avisos.ruim('Escreva só números, ou deixe vazio para não ter limite.');
    void guarda(x, { teto: n, ate: prazo === 'tempo' ? ate : null, motivo: motivo.trim() });
  }
</script>

<Espera {f} n={7} />
{#if f.v}<p class="apoio alto">Limite nunca para uma consulta, uma receita nem o caixa. Aqui dá para combinar outro número só com esta clínica.</p>
  <ul>{#each f.v.itens as x (x.id)}<li>
    <div class="linha"><b class="cresce">{LIMITES[x.id]?.t ?? x.nome}</b><span class={{ cheio: x.teto !== null && x.usado >= x.teto }}>{so(x.id, x.usado)}{x.teto === null ? ', sem limite' : ` de ${so(x.id, x.teto)}`}</span>{#if manda}<button class="bt solto" aria-expanded={mexe === x.id} onclick={() => (mexe === x.id ? (mexe = null) : abre(x))}>Mudar</button>{/if}</div>
    {#if x.teto !== null}<i class={{ cheio: x.usado >= x.teto }}><u style:--p={parte(x.usado, x.teto)}></u></i>{/if}
    {#if x.excecao}<small>Combinado{x.excecao.ate ? ` até ${diaCheio(x.excecao.ate)}` : ' sem prazo'}: {x.excecao.motivo}. No plano {x.do_plano === null ? 'não há limite' : x.do_plano === 0 ? 'não há nenhuma' : `são ${so(x.id, x.do_plano)}`}.</small>{/if}
    {#if mexe === x.id}<form class="pilha caixa surge" onsubmit={(e) => manda_um(e, x)}><div class="par"><label class="campo"><span>Quanto cabe{x.id === 'arquivos_mb' ? ', em MB' : ''}</span><input class="entrada" inputmode="numeric" placeholder="Sem limite" data-foco {@attach foca} bind:value={teto} /></label><div class="campo"><span>Por quanto tempo</span><Segmento nome="Por quanto tempo" cheio opcoes={[{ v: 'tempo', t: 'Até um dia' }, { v: 'sempre', t: 'Sem prazo' }]} valor={prazo} onmuda={(v) => (prazo = v)} /></div></div>{#if prazo === 'tempo'}<div class="campo"><span>Último dia</span><Data nome="Último dia do combinado" valor={ate} min={hoje} curto onmuda={(d) => (ate = d)} /></div>{/if}<label class="campo"><span>Por quê</span><input class="entrada" required minlength="3" maxlength="200" bind:value={motivo} /></label>{#if x.id === 'pessoas'}<p class="apoio">A mensalidade continua a mesma. Para cobrar por isso, combine outro valor em Dinheiro.</p>{/if}<div class="linha quebra"><button class="bt tinta" disabled={indo}>Combinar</button>{#if x.excecao}<button type="button" class="bt" disabled={indo} onclick={() => guarda(x, null)}>Voltar ao plano</button>{/if}<button type="button" class="bt solto" onclick={() => (mexe = null)}>Desistir</button></div></form>{/if}
  </li>{/each}</ul>{/if}

<style>
  .alto {
    margin-bottom: 10px;
  }
  li {
    padding: 10px 0 14px;
    border-top: 1px solid var(--linha);
  }
  b {
    font-weight: 600;
  }
  span.cheio {
    color: var(--atencao);
    font-weight: 600;
  }
  i {
    display: block;
    height: 6px;
    margin-top: 4px;
    border-radius: 3px;
    background: var(--linha);
    overflow: hidden;
  }
  u {
    display: block;
    height: 100%;
    background: var(--cor);
    transform: scaleX(var(--p));
    transform-origin: 0;
  }
  i.cheio u {
    background: var(--atencao);
  }
  small {
    display: block;
    margin-top: 8px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .caixa {
    margin-top: 12px;
    padding: 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .par {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }
  @media (max-width: 560px) {
    .par {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
