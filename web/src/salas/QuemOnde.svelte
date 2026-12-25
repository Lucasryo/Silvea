<script lang="ts">
  import { onMount } from 'svelte';
  import Grupo from '../config/Grupo.svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Id } from '../nucleo/tipos';
  import { plural } from '../nucleo/texto';
  import type { Atende } from '../primeiro/passos';
  import type { Coisa } from './catalogo';

  /** A sala de cada um: é ela que vem escrita quando se marca um horário com a pessoa. */
  const { salas }: { salas: Coisa[] } = $props();
  const pode = sessao.pode('GerenciarUsuarios');
  type Um = Atende & { encaixes_dia?: number | null };
  let v = $state.raw<Um[] | null>(null);
  const busca = (): Promise<void> => le<{ itens: Um[] }>('/profissionais').then((r) => void (v = r.itens.filter((a) => a.ativo)), () => {});
  onMount(() => void (pode && busca()));
  const troca = (a: Um, sala_id: Id | null): Promise<void> => guarda(a, { sala_id }, sala_id ? `${a.curto} atende em ${salas.find((s) => s.id === sala_id)?.nome ?? ''}.` : `${a.curto} ficou sem sala fixa.`);
  /** Quem barra é o servidor, na hora de marcar. Aqui só se diz quantos. */
  const limita = (a: Um, n: number | null): Promise<void> => guarda(a, { encaixes_dia: n }, n === null ? `${a.curto} recebe encaixe sem limite.` : n === 0 ? `${a.curto} não recebe encaixe.` : `${a.curto} recebe até ${plural(n, 'encaixe', 'encaixes')} por dia.`);
  async function guarda(a: Um, m: Partial<Pick<Um, 'sala_id' | 'encaixes_dia'>>, diz: string): Promise<void> {
    v = v!.map((x) => (x.id === a.id ? { ...x, ...m } : x));
    try {
      const r = await pede<Um>('PATCH', `/profissionais/${a.id}`, { versao: a.versao, ...m });
      v = v!.map((x) => (x.id === a.id ? r : x));
      avisos.mostra(diz);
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
  {#if sessao.tem('encaixe_certo')}
    <Grupo titulo="Encaixes por dia" sub="Acima do limite, só a gerência põe">
      {#each v as a (a.id)}
        <label class="linha-quem"><span class="cresce">{a.curto}</span><select class="entrada" value={a.encaixes_dia ?? ''} onchange={(e) => limita(a, e.currentTarget.value === '' ? null : Number(e.currentTarget.value))}><option value="">Sem limite</option><option value={0}>Não recebe</option>{#each [1, 2, 3, 4, 5, 6, 8, 10] as n (n)}<option value={n}>{plural(n, 'encaixe', 'encaixes')}</option>{/each}</select></label>
      {/each}
    </Grupo>
  {/if}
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
