<script lang="ts">
  import Quando from '../dinheiro/Quando.svelte';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto, somaDias } from '../nucleo/tempo';
  import type { Dia } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Puxador from '../pecas/novas/Puxador.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { divide, type Deve } from './regra';

  /** O combinado: um dia, ou um dia e as vezes. Uma vez só é promessa; mais de uma, as contas viram parcelas novas. */
  const { d, vezes: comeca = 1, de, onfecha, onmudou }: { d: Deve; vezes?: number; de: Origem; onfecha: () => void; onmudou: () => Promise<void> } = $props();
  const id = uuid7();
  // svelte-ignore state_referenced_locally
  let vezes = $state(comeca);
  let dia = $state<Dia | ''>('');
  let texto = $state('');
  let indo = $state(false);
  let erro = $state('');
  const partes = $derived(divide(d.soma, vezes));
  const mes = (n: number): string => {
    if (!dia) return '';
    const [a, m, x] = dia.split('-').map(Number) as [number, number, number];
    const alvo = new Date(Date.UTC(a, m - 1 + n, 1));
    const fim = new Date(Date.UTC(alvo.getUTCFullYear(), alvo.getUTCMonth() + 1, 0)).getUTCDate();
    return diaCurto(`${alvo.toISOString().slice(0, 8)}${String(Math.min(x, fim)).padStart(2, '0')}`);
  };
  async function manda(fecha: () => void): Promise<void> {
    if (!dia || indo) return;
    indo = true;
    erro = '';
    try {
      if (vezes > 1) await pede('POST', `/devedores/${d.paciente_id}/parcelar`, { id, contas: d.contas.map((c) => ({ id: c.id, versao: c.versao })), parcelas: vezes, vence_em: dia });
      else await pede('POST', `/devedores/${d.paciente_id}/conversas`, { id, como: 'prometeu', promete: dia, texto: texto.trim() || null });
      await onmudou();
      fecha();
      avisos.mostra(vezes > 1 ? `${d.nome}: ${vezes} parcelas no caixa` : `${d.nome} fica para ${diaCurto(dia)}`);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop capa="recebe" titulo="O que combinaram?" sub="{d.nome}, {reais(d.soma)}" {de} largura={420} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => { e.preventDefault(); void manda(fecha); }}>
      <Quando nome={vezes > 1 ? 'Primeira parcela' : 'Paga em que dia'} opcoes={[{ v: sessao.hoje, t: 'Hoje' }, { v: somaDias(sessao.hoje, 1), t: 'Amanhã' }, { v: somaDias(sessao.hoje, 7), t: 'Em uma semana' }, { v: somaDias(sessao.hoje, 15), t: 'Em 15 dias' }]} valor={dia || null} onmuda={(x) => (dia = x)} min={sessao.hoje} max={somaDias(sessao.hoje, 180)} />
      <Puxador rotulo="Em quantas vezes" diz={vezes === 1 ? 'Uma só' : `${vezes} vezes`} min={1} max={12} bind:v={vezes} />
      <ol class="partes" aria-label="As parcelas">{#each partes as v, i (i)}<li class="surge"><b>{reais(v)}</b>{#if dia}<small>{mes(i)}</small>{/if}</li>{/each}</ol>
      {#if vezes === 1}<label class="campo"><span>O que a pessoa disse, se ajudar</span><input class="entrada" maxlength="500" bind:value={texto} /></label>
      {:else}<p class="miudo">As contas vencidas saem e estas entram no lugar. O total é o mesmo, sem multa nem juro.</p>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={!dia || indo}>{indo ? 'Guardando' : vezes > 1 ? 'Pôr as parcelas no caixa' : 'Guardar o combinado'}</button>
    </form>
  {/snippet}
</Pop>

<style>
  .partes {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .partes li {
    flex: 1 1 84px;
    padding: 7px 10px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    font-variant-numeric: tabular-nums;
  }
  small {
    display: block;
    color: var(--tinta-3);
    font-size: 12.5px;
  }
</style>
