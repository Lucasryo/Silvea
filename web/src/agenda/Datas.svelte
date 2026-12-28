<script lang="ts">
  import { busca, le } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCurto, diaDaSemana, horaDe, partes, SEMANA } from '../nucleo/tempo';
  import type { Dia, Id, Instante, Lista } from '../nucleo/tipos';
  import { dataFalada, impede, porMes, porque, type Ponto, type VagaPerto } from './serie';

  /**
   * As datas de uma série numa olhada só: a que cabe é um número quieto, a que não cabe chama e se abre com os
   * livres mais perto. Qualquer uma troca, uma por uma, sem perder as outras.
   */
  export interface Data { chave: string; inicio: Instante; trocada: boolean; /** Quando esta data é de outro serviço que o da série. */ tipo?: Id; dur?: number }
  interface Props { itens: Data[]; pontos: ReadonlyMap<Instante, Ponto>; prof: Id; tipo: Id; dur: number; ontroca: (chave: string, inicio: Instante | null) => void; onpula?: ((chave: string) => void) | undefined; pula?: string; deixa?: string }
  const { itens, pontos, prof, tipo, dur, ontroca, onpula, pula = 'Pular esta', deixa = 'Voltar à data de antes' }: Props = $props();

  const meses = $derived(porMes(itens, sessao.fuso));
  const presas = $derived(itens.filter((x) => impede(pontos.get(x.inicio))));
  let tocada = $state<string | null>(null);
  /** Sem ninguém escolher, a primeira que não cabe já vem aberta. */
  const aberta = $derived(itens.find((x) => x.chave === tocada) ?? presas[0]);
  const ponto = $derived(aberta && pontos.get(aberta.inicio));
  let outroDia = $state<Dia>('');
  let doDia = $state.raw<VagaPerto[] | null>(null);
  const comum = $derived(itens.length ? horaDe(itens.find((x) => !x.trocada)?.inicio ?? itens[0]!.inicio, sessao.fuso) : '');
  const ops = $derived(doDia ?? ponto?.perto ?? []);

  async function buscaDia(dia: Dia): Promise<void> {
    outroDia = dia;
    if (!dia) return void (doDia = null);
    const r = await le<Lista<VagaPerto>>(`/agenda/vagas${busca({ profissional_id: prof, tipo_id: aberta?.tipo ?? tipo, de: dia, dias: 1, duracao_min: aberta?.dur ?? dur })}`).catch(() => ({ itens: [] as VagaPerto[] }));
    if (outroDia === dia) doDia = r.itens;
  }
  function toca(x: Data): void {
    const fecha = tocada === x.chave;
    tocada = fecha ? null : x.chave;
    doDia = null;
    outroDia = '';
    if (!fecha && !pontos.get(x.inicio)?.perto.length) void buscaDia(partes(x.inicio, sessao.fuso).dia);
  }
  function solta(): void {
    tocada = null;
    doDia = null;
    outroDia = '';
  }
  const nome = (x: Data): string => {
    const p = pontos.get(x.inicio);
    return `${dataFalada(x.inicio, sessao.fuso)}: ${p ? porque(p) : 'conferindo'}${x.trocada ? ', trocada' : ''}`;
  };
</script>

<div class="fita" role="group" aria-label="Datas">
  {#each meses as m, i (m.mes + i)}
    <span class="mes">{m.mes}</span>
    <div class="dias">
      {#each m.itens as x (x.chave)}
        {const p = $derived(pontos.get(x.inicio))}
        {const h = $derived(horaDe(x.inicio, sessao.fuso))}
        <button type="button" class={['dia', { presa: impede(p), fora: p?.por_que === 'fora_do_horario', trocada: x.trocada }]} aria-pressed={x === aberta} aria-label={nome(x)} onclick={() => toca(x)}>
          <b>{partes(x.inicio, sessao.fuso).dia.slice(8)}</b><small>{SEMANA[diaDaSemana(partes(x.inicio, sessao.fuso).dia)]!.slice(0, 3)}{h === comum ? '' : ` ${h}`}</small>
        </button>
      {/each}
    </div>
  {/each}
</div>

{#if aberta}
  {#key aberta.chave}
    <div class="troca" aria-live="polite">
      <p><b>{alta(dataFalada(aberta.inicio, sessao.fuso))}</b>{#if ponto}, <span class={{ ruim: !ponto.livre }}>{porque(ponto)}</span>{/if}</p>
      {#if ops.length}
        <div class="linha quebra" role="group" aria-label="Trocar por">
          {#each ops.slice(0, 12) as v (v.inicio)}<button type="button" class="pilula" onclick={() => { ontroca(aberta.chave, v.inicio); solta(); }}>{doDia ? horaDe(v.inicio, sessao.fuso) : dataFalada(v.inicio, sessao.fuso)}</button>{/each}
        </div>
      {:else if doDia && outroDia}<p class="miudo">Nada livre em {diaCurto(outroDia)}. Tente outro dia.</p>{/if}
      <div class="linha quebra">
        <label class="outro"><span>Outro dia</span><input class="entrada" type="date" min={sessao.hoje} value={outroDia} onchange={(e) => void buscaDia(e.currentTarget.value)} /></label>
        <span class="cresce"></span>
        {#if aberta.trocada}<button type="button" class="bt solto" onclick={() => { ontroca(aberta.chave, null); solta(); }}>{deixa}</button>{/if}
        {#if onpula && !(pula !== 'Pular esta' && aberta.trocada)}<button type="button" class="bt solto" onclick={() => { onpula(aberta.chave); solta(); }}>{pula}</button>{/if}
      </div>
    </div>
  {/key}
{/if}

<style>
  .fita {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 8px 12px;
    align-items: baseline;
  }
  .mes {
    color: var(--tinta-2);
    font-size: 12px;
    font-weight: 500;
  }
  .dias {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .dia {
    display: flex;
    align-items: baseline;
    gap: 5px;
    min-height: var(--alvo);
    min-width: var(--alvo);
    padding: 0 9px;
    border: 1px solid var(--linha);
    border-radius: var(--r-p, 7px);
    line-height: var(--alvo);
    transition: background-color 180ms, border-color 180ms;
  }
  .dia:hover {
    background: var(--nevoa);
  }
  .dia b {
    font-size: 13px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .dia small {
    color: var(--tinta-2);
    font-size: 12px;
  }
  .trocada {
    border-color: var(--tinta-2);
  }
  .fora {
    border-style: dashed;
    border-color: var(--atencao);
  }
  .presa {
    border-color: var(--atencao);
    background: var(--atencao-suave);
  }
  .presa b {
    color: var(--atencao);
    text-decoration: line-through;
  }
  .presa small {
    color: var(--atencao);
  }
  .dia[aria-pressed='true'] {
    border-color: var(--cor);
    box-shadow: 0 0 0 1px var(--cor);
  }
  .troca {
    display: grid;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
    font-size: 13px;
    animation: sobe 220ms var(--curva);
  }
  .troca .pilula {
    background: var(--papel);
  }
  .ruim {
    color: var(--atencao);
  }
  .outro {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--tinta-2);
  }
  .outro .entrada {
    width: 148px;
  }
</style>
