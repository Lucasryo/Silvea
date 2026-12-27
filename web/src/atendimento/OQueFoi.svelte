<script lang="ts">
  import { quemSao } from '../agenda/quem.svelte';
  import { quanto } from '../agenda/quanto.svelte';
  import Servico from '../agenda/Servico.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Id } from '../nucleo/tipos';

  /** A consulta começou sem horário: o que foi feito diz quanto falta receber. O preço só aparece para quem vê dinheiro. */
  interface Props { paciente: Id; prof: Id; tipo: Id | ''; onescolhe: (tipo: Id) => void }
  const { paciente, prof, tipo, onescolhe }: Props = $props();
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
  <Servico so {prof} {tipo} {precos} onescolhe={(t) => onescolhe(t)} />
  <p class="miudo">{tipo ? '' : 'Escolha o que foi feito. '}Começou sem horário marcado, e entra no dia como encaixe.</p>
</div>

<style>
  div {
    display: grid;
    gap: 6px;
  }
</style>
