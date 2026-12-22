<script lang="ts">
  import { onMount } from 'svelte';
  import Grupo from '../config/Grupo.svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Id } from '../nucleo/tipos';
  import type { Atende } from '../primeiro/passos';
  import type { Coisa } from './catalogo';

  /** A sala de cada um: é ela que vem escrita quando se marca um horário com a pessoa. */
  const { salas }: { salas: Coisa[] } = $props();
  const pode = sessao.pode('GerenciarUsuarios');
  let v = $state.raw<Atende[] | null>(null);
  const busca = (): Promise<void> => le<{ itens: Atende[] }>('/profissionais').then((r) => void (v = r.itens.filter((a) => a.ativo)), () => {});
  onMount(() => void (pode && busca()));
  async function troca(a: Atende, sala_id: Id | null): Promise<void> {
    v = v!.map((x) => (x.id === a.id ? { ...x, sala_id } : x));
    try {
      const r = await pede<Atende>('PATCH', `/profissionais/${a.id}`, { versao: a.versao, sala_id });
      v = v!.map((x) => (x.id === a.id ? r : x));
      avisos.mostra(sala_id ? `${a.curto} atende em ${salas.find((s) => s.id === sala_id)?.nome ?? ''}.` : `${a.curto} ficou sem sala fixa.`);
    } catch (e) {
      avisos.ruim(ehErro(e, 'versao_antiga') ? `${a.curto} mudou em outro computador. Mostrei como está agora.` : recado(e));
      await busca();
    }
  }
</script>

{#if pode && v?.length}
  <Grupo titulo="Onde cada um atende" sub="Vem escrita ao marcar, e dá para trocar">
    {#each v as a (a.id)}{const velha = $derived(a.sala_id && !salas.some((s) => s.id === a.sala_id))}
      <label class="linha-quem"><span class="cresce">{a.curto}{#if velha}<small>A sala fixa saiu de uso</small>{/if}</span><select class="entrada" value={velha ? '' : (a.sala_id ?? '')} onchange={(e) => troca(a, e.currentTarget.value || null)}><option value="">{velha ? 'Escolha outra' : 'Sem sala fixa'}</option>{#each salas as s (s.id)}<option value={s.id}>{s.nome}</option>{/each}</select></label>
    {/each}
  </Grupo>
{/if}

<style>
  .linha-quem {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 52px;
    padding: 6px 10px 6px 14px;
  }
  .linha-quem + .linha-quem {
    border-top: 1px solid var(--linha);
  }
  select {
    width: 210px;
    min-height: var(--alvo);
  }
  small {
    display: block;
    color: var(--atencao);
    font-size: 13px;
  }
  @media (max-width: 560px) {
    select {
      width: 170px;
    }
  }
</style>
