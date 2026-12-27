<script lang="ts">
  import { quemSao } from '../agenda/quem.svelte';
  import { quanto } from '../agenda/quanto.svelte';
  import type { Opcao } from '../agenda/servico';
  import Servico from '../agenda/Servico.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Id } from '../nucleo/tipos';
  import type { Servicos } from './ficha.svelte';

  /** A consulta começou sem horário: o que foi feito diz quanto falta receber. O preço só aparece para quem vê dinheiro. */
  interface Props { paciente: Id; prof: Id; servicos: Servicos['itens']; /** O que a recepção marcou no meio da consulta: vem escolhido, porque alguém escolheu. */ marcado?: Servicos['marcado'] | undefined; tipo: Id | ''; onescolhe: (tipo: Id) => void }
  const { paciente, prof, servicos, marcado = null, tipo, onescolhe }: Props = $props();
  const lista = $derived.by((): Opcao[] => {
    const fora = marcado && !servicos.some((s) => s.id === marcado.tipo_id) ? [{ ...marcado, id: marcado.tipo_id }] : [];
    return [...fora, ...servicos].map((s) => ({ tipo: s.id, prof, nome: s.nome, area: s.especialidade ?? '', curto: '', dur: s.duracao_min }));
  });
  /** Vazio é que ainda não se sabe, ou que esta pessoa não vê quem paga. Nulo é particular. */
  const ficha = $derived(sessao.pode('EditarAgenda') ? quemSao.de(paciente)?.convenio : undefined);
  $effect(() => void quemSao.busca(paciente));
  $effect(() => {
    if (ficha !== undefined) void quanto.busca(ficha?.id ?? null, sessao.hoje);
  });
  /** Convênio só escrito na ficha: não há preço para dizer, e o particular enganaria. */
  const precos = $derived(ficha === undefined || (ficha && !ficha.id) ? null : quanto.de(ficha?.id ?? null, sessao.hoje));
</script>

<div>
  <Servico so {lista} {prof} {tipo} {precos} onescolhe={(t) => onescolhe(t)} />
  <p class="miudo">{#if marcado}A recepção marcou {marcado.nome} durante a consulta. Se foi outro serviço, troque aqui.{:else}{tipo ? '' : 'Escolha o que foi feito. '}Começou sem horário marcado, e entra no dia como encaixe.{/if}</p>
</div>

<style>
  div {
    display: grid;
    gap: 6px;
  }
</style>
