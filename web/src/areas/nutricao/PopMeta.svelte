<script lang="ts">
  import { onMount } from 'svelte';
  import { le } from '../../nucleo/api';
  import type { Origem } from '../../pecas/lugar';
  import Pop from '../../pecas/Pop.svelte';
  import { fichasDaClinica } from '../ficha/estado.svelte';
  import { escreve, leNumero } from '../numero';
  import type { Avaliacao, Conta } from '../tipos';
  import type { Mesa } from './mesa.svelte';
  import { MACROS } from './regra';

  /** A meta é de quem atende. O gasto calculado na ficha aparece ao lado, com a fórmula, para não digitar de novo. */
  const { m, paciente, de, onfecha }: { m: Mesa; paciente: string | null; de: Origem; onfecha: () => void } = $props();
  const CAMPOS = [['kcal', 'Caloria', 'kcal'], ...MACROS.map(([k, n]) => [k, n, 'g'] as const)] as const;
  // svelte-ignore state_referenced_locally
  let t = $state<Record<string, string>>(Object.fromEntries(CAMPOS.map(([k]) => [k, escreve(m.meta?.[k], 0).replace(/\./g, '')])));
  let erro = $state('');
  let gastos = $state.raw<{ c: Conta; v: number }[]>([]);
  let peso = $state<number | null>(null);
  onMount(() => {
    if (!paciente) return;
    Promise.all([fichasDaClinica(), le<{ itens: Avaliacao[] }>(`/pacientes/${paciente}/avaliacoes`)]).then(([fs, a]) => {
      const f = fs.find((x) => x.contas.some((c) => c.unidade === 'kcal'));
      const u = a.itens.filter((x) => x.ficha === f?.id);
      gastos = f ? f.contas.filter((c) => c.unidade === 'kcal').flatMap((c) => { const v = u.find((x) => typeof x.contas[c.id] === 'number')?.contas[c.id]; return typeof v === 'number' ? [{ c, v }] : []; }) : [];
      const p = u.find((x) => typeof x.valores['peso'] === 'number')?.valores['peso'];
      peso = typeof p === 'number' ? p : null;
    }, () => {});
  });
  function guarda(e: SubmitEvent, fecha: () => void): void {
    e.preventDefault();
    const v = Object.fromEntries(CAMPOS.map(([k]) => [k, leNumero(t[k] ?? '')]));
    if (Object.values(v).some((x) => Number.isNaN(x) || (x !== null && (x < 0 || x > 20000)))) return void (erro = 'Só número nas metas.');
    const alguma = Object.values(v).some((x) => x !== null);
    m.mexe(() => (m.meta = alguma ? { kcal: v['kcal'] ?? null, proteina: v['proteina'] ?? null, carbo: v['carbo'] ?? null, gordura: v['gordura'] ?? null } : null));
    fecha();
  }
</script>

<Pop capa="grafico" titulo="Meta do dia" sub="Só o que você quiser acompanhar." {de} largura={400} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => guarda(e, fecha)}>
      {#each gastos as g (g.c.id)}<button type="button" class="gasto" onclick={() => (t['kcal'] = String(Math.round(g.v)))}><span><b>{g.c.nome}: {escreve(g.v, 0)} kcal</b><small>{g.c.formula}. {g.c.fonte}</small></span><em>Usar</em></button>{/each}
      <div class="q">{#each CAMPOS as [k, n, u], i (k)}{const x = $derived(leNumero(t[k] ?? ''))}<label class="campo"><span>{n}, {u}</span><input class="entrada" inputmode="decimal" bind:value={t[k]} data-foco={i ? undefined : true} autocomplete="off" />{#if k !== 'kcal' && peso && x}<small>{escreve(x / peso, 1)} g por kg</small>{/if}</label>{/each}</div>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo">Guardar a meta</button>
    </form>
  {/snippet}
</Pop>

<style>
  .q {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
    align-items: start;
  }
  .gasto {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 12px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    text-align: left;
  }
  .gasto:hover {
    background: var(--nevoa);
  }
  b,
  em {
    font-style: normal;
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
</style>
