<script lang="ts">
  import { onMount } from 'svelte';
  import type { Plano } from '../gestao/tipos';
  import { LIMITES, ORDEM, type IdLimite } from '../ligacoes/limites';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import type { Limites } from './empresa';
  import { noSite, pessoasNoSite } from './noSite';
  import { posso } from './posso.svelte';

  /** O que cabe em cada plano, lado a lado. Escreve na casa e sai: guardou, e dá para voltar. Vazio é sem limite. */
  const { planos, onplano }: { planos: Plano[]; onplano: (p: Plano) => void } = $props();
  interface Um { versao: number; limites: Limites }
  let v = $state.raw<Record<string, Um>>({});
  let erro = $state('');
  const manda = $derived(posso('cobranca'));
  const carrega = (): Promise<void> => Promise.all(planos.map((p) => le<Um>(`/plataforma/planos/${p.id}/limites`).then((x) => [p.id, x] as const))).then((l) => void ((v = Object.fromEntries(l)), (erro = '')), (e: unknown) => void (erro = recado(e)));
  onMount(() => void carrega());
  /** Arquivo se escreve em GB, que é como se fala. O servidor guarda em MB. */
  const noCampo = (id: IdLimite, n: number | null | undefined): string => (n == null ? '' : id === 'arquivos_mb' ? String(+(n / 1024).toFixed(2)).replace('.', ',') : String(n));
  function leCampo(id: IdLimite, t: string): number | null | undefined {
    if (!t.trim()) return null;
    const n = Number(t.trim().replace(/\./g, '').replace(',', '.'));
    if (!Number.isFinite(n) || n < 0) return undefined;
    return id === 'arquivos_mb' ? Math.round(n * 1024) : Math.round(n);
  }
  async function guarda(p: Plano, id: IdLimite, n: number | null, volta = true): Promise<void> {
    const antes = v[p.id]!;
    try {
      const r = await pede<Partial<Um> | undefined>('PUT', `/plataforma/planos/${p.id}/limites`, { versao: antes.versao, limites: { [id]: n } }, { repete: false });
      v = { ...v, [p.id]: { versao: r?.versao ?? antes.versao + 1, limites: r?.limites ?? { ...antes.limites, [id]: n } } };
      // É a mesma conta do limite de pessoas do plano, e a versão subiu: a ficha do plano não pode abrir velha.
      const agora = v[p.id]!;
      onplano({ ...p, versao: agora.versao, usuarios_ate: agora.limites.pessoas ?? null });
      avisos.mostra(`${p.nome}: ${LIMITES[id].t.toLowerCase()}, ${n === null ? 'sem limite' : noCampo(id, n) + (id === 'arquivos_mb' ? ' GB' : '')}.`, volta ? () => void guarda(p, id, antes.limites[id] ?? null, false) : undefined);
    } catch (e) {
      avisos.ruim(recado(e));
      if (ehErro(e, 'versao_antiga')) await carrega();
    }
  }
  function saiu(p: Plano, id: IdLimite, e: Event): void {
    const c = e.currentTarget as HTMLInputElement;
    const n = leCampo(id, c.value);
    const era = v[p.id]!.limites[id] ?? null;
    if (n === undefined) {
      c.value = noCampo(id, era);
      return void avisos.ruim('Escreva só números, ou deixe vazio para não ter limite.');
    }
    if (n !== era) void guarda(p, id, n);
  }
</script>

{#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={carrega}>Tentar de novo</button></p>
{:else if !Object.keys(v).length}<Osso n={7} />
{:else}
  <div class="quadro"><table>
    <thead><tr><th scope="col">Cabe em cada plano</th>{#each planos as p (p.id)}<th scope="col">{p.nome}</th>{/each}</tr></thead>
    <tbody>{#each ORDEM as id (id)}<tr><th scope="row"><b>{LIMITES[id].t}{id === 'arquivos_mb' ? ', em GB' : id.endsWith('_mes') ? ' por mês' : id.endsWith('_dia') ? ' por dia' : ''}</b><small>{LIMITES[id].passou}</small></th>{#each planos as p (p.id)}{const site = $derived(noSite(p.id))}<td>{#if manda}<input inputmode="decimal" aria-label="{LIMITES[id].t} no plano {p.nome}" placeholder="Sem limite" value={noCampo(id, v[p.id]?.limites[id])} onchange={(e) => saiu(p, id, e)} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} />{:else}{noCampo(id, v[p.id]?.limites[id]) || 'Sem limite'}{/if}{#if id === 'pessoas' && v[p.id] && site && site.ate !== (v[p.id]!.limites.pessoas ?? null)}<small class="foge">{pessoasNoSite(site)}.</small>{/if}</td>{/each}</tr>{/each}</tbody>
  </table></div>
  <p class="apoio">Vale na hora para todas as clínicas do plano. Quem tem um combinado próprio, na ficha, continua com ele.</p>
{/if}

<style>
  .quadro {
    margin-bottom: 12px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow-x: auto;
  }
  table {
    width: 100%;
    border-spacing: 0;
  }
  thead th {
    padding: 10px 14px;
    background: var(--nevoa);
    font-size: 13px;
    font-weight: 600;
    text-align: left;
    white-space: nowrap;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
  }
  .foge {
    padding: 0 14px 10px;
    color: var(--atencao);
    font-weight: 500;
  }
  tbody th {
    min-width: 230px;
    max-width: 420px;
    padding: 11px 14px;
    font-weight: 400;
    text-align: left;
  }
  tbody :is(th, td) {
    border-top: 1px solid var(--linha);
  }
  th b {
    font-weight: 600;
  }
  td,
  thead th + th {
    border-left: 1px solid var(--linha);
  }
  td {
    width: 132px;
    padding: 0;
  }
  td:not(:has(input)) {
    padding: 11px 14px;
  }
  input {
    width: 100%;
    min-width: 104px;
    height: 64px;
    padding: 0 14px;
    border: 0;
    background: none;
    font-weight: 600;
  }
  input::placeholder {
    color: var(--tinta-3);
    font-weight: 400;
  }
  input:hover {
    background: var(--nevoa);
  }
  input:focus {
    background: var(--suave);
    outline: 2px solid var(--cor);
    outline-offset: -2px;
  }
  @media (max-width: 760px) {
    tbody th {
      position: sticky;
      left: 0;
      min-width: 150px;
      background: #fff;
    }
    tbody small {
      display: none;
    }
  }
</style>
