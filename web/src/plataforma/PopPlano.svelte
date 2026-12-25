<script lang="ts">
  import { posso } from './posso.svelte';
  import { onMount } from 'svelte';
  import type { ClinicaDaPlataforma, Plano } from '../gestao/tipos';
  import Chave from '../modulos/Chave.svelte';
  import { GRUPOS } from '../modulos/regra';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { leReais, noCampo } from '../nucleo/dinheiro';
  import { lista, plural } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { slugDe } from './dados';
  import { seAdministra, type Recurso } from './recursos';

  /** O preço, o limite e o que o plano leva. Tirar um recurso mostra antes quais clínicas o perdem. */
  interface Props { p: Plano | null; planos: Plano[]; suas: ClinicaDaPlataforma[]; de: Origem; onfecha: () => void; onplano: (p: Plano) => void }
  const { p, planos, suas, de, onfecha, onplano }: Props = $props();
  // svelte-ignore state_referenced_locally
  let nome = $state(p?.nome ?? '');
  // svelte-ignore state_referenced_locally
  let preco = $state(noCampo(p?.preco ?? null));
  // svelte-ignore state_referenced_locally
  let ate = $state(p?.usuarios_ate?.toString() ?? '');
  // svelte-ignore state_referenced_locally
  let fora = $state<string[]>([...(p?.fora ?? [])]);
  let todos = $state.raw<Recurso[] | null>(null);
  let erro = $state('');
  let indo = $state(false);
  onMount(() => {
    le<{ itens: Recurso[] }>('/plataforma/recursos').then((r) => (todos = r.itens.filter(seAdministra)), (e: unknown) => (erro = recado(e)));
  });
  const v = $derived(leReais(preco));
  const saem = $derived(fora.filter((m) => !p?.fora.includes(m)));
  const grupos = $derived(GRUPOS.map((g) => ({ ...g, m: (todos ?? []).filter((r) => r.grupo === g.v) })).filter((g) => g.m.length));
  const vira = (id: string): void => void (fora = fora.includes(id) ? fora.filter((x) => x !== id) : [...fora, id]);
  const manda = (id: string, c: Omit<Plano, 'id'>): Promise<Plano> => pede<Plano>('PUT', `/plataforma/planos/${id}`, c, { repete: false });
  async function guarda(fecha: () => void): Promise<void> {
    const id = p?.id ?? slugDe(nome);
    if (!p && planos.some((x) => x.id === id)) return void (erro = 'Já existe um plano com este nome.');
    indo = true;
    erro = '';
    try {
      const n = await manda(id, { versao: p?.versao ?? 0, nome: nome.trim(), preco: v!, usuarios_ate: ate.trim() ? Number(ate) : null, fora });
      onplano(n);
      fecha();
      avisos.mostra(p ? `Plano ${n.nome} mudado.` : `Plano ${n.nome} criado.`, p ? () => void manda(id, { ...p, versao: n.versao }).then(onplano, (e: unknown) => avisos.ruim(recado(e))) : undefined);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop capa="preco" titulo={p ? `Plano ${p.nome}` : 'Plano novo'} sub={p ? (suas.length ? `${plural(suas.length, 'clínica está nele', 'clínicas estão nele')}. A mudança vale para todas, na hora.` : 'Nenhuma clínica está nele.') : 'Depois é só escolher na ficha da clínica.'} tipo="gaveta" {de} largura={520} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" id="plano" onsubmit={(e) => { e.preventDefault(); void guarda(fecha); }}>
      <label class="campo"><span>Nome</span><input class="entrada" required minlength="2" maxlength="40" data-foco bind:value={nome} /></label>
      <div class="par"><label class="campo"><span>Preço por mês</span><input class="entrada" inputmode="decimal" required bind:value={preco} /></label><label class="campo"><span>Até quantas pessoas</span><input class="entrada" inputmode="numeric" pattern="[0-9]*" placeholder="Sem limite" bind:value={ate} /></label></div>
      <p class="apoio">Quem tem valor combinado na ficha continua pagando o combinado.</p>
      <h2>O que o plano leva</h2>
      {#if !todos}{#if !erro}<Osso n={6} />{/if}
      {:else}<div class="leva">{#each grupos as g (g.v)}<h3>{g.t}</h3>{#each g.m as r (r.id)}<div class="um"><span class={['cresce', { sai: fora.includes(r.id) }]}><b>{r.nome}</b><small>{r.texto}</small></span><Chave nome={r.nome} on={!fora.includes(r.id)} onmuda={() => vira(r.id)} /></div>{/each}{/each}</div>{/if}
    </form>
  {/snippet}
  {#snippet pe()}
    <div class="pe">
      {#if saem.length && suas.length}<p class="surge"><b>{lista(suas.slice(0, 3).map((c) => c.nome))}{suas.length > 3 ? ` e mais ${suas.length - 3}` : ''}</b> {suas.length > 1 ? 'perdem' : 'perde'} {lista(saem.map((m) => todos?.find((r) => r.id === m)?.nome ?? m))} agora. O que já foi feito continua guardado, e quem ganhou à parte continua com ele.</p>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if posso('cobranca')}<button class="bt tinta todo" form="plano" disabled={indo || v === null || nome.trim().length < 2}>{p ? 'Guardar o plano' : 'Criar o plano'}</button>{:else}<p class="apoio">Quem muda plano é o financeiro ou quem é dono.</p>{/if}
    </div>
  {/snippet}
</Pop>

<style>
  .par {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }
  h2 {
    margin-top: 6px;
    font-size: 14px;
    font-weight: 600;
  }
  h3 {
    padding: 14px 0 4px;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 550;
  }
  .um {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 52px;
    padding: 6px 0;
    border-bottom: 1px solid var(--linha);
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 550;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .sai {
    opacity: 0.6;
  }
  .pe {
    display: grid;
    gap: 10px;
    width: 100%;
  }
  .pe b {
    display: inline;
  }
</style>
