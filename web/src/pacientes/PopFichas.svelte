<script lang="ts">
  import type { Id } from '../nucleo/tipos';
  import VerPapel from '../papel/VerPapel.svelte';
  import type { Origem } from '../pecas/lugar';

  /** As duas fichas: de uma pessoa, ou em branco para a pilha do balcão. */
  const { paciente, de, onfecha }: { paciente?: { id: Id; nome: string } | undefined; de: Origem | undefined; onfecha: () => void } = $props();
  const base = $derived(paciente ? `/pacientes/${paciente.id}/papel` : '/pacientes/papel');
</script>

<VerPapel
  titulo={paciente ? 'Imprimir a ficha' : 'Fichas em branco'}
  sub={paciente?.nome ?? 'Para preencher à mão'}
  folhas={[{ nome: 'Cadastro', caminho: `${base}?modelo=cadastro` }, { nome: paciente ? 'Atendimento, para escrever' : 'Atendimento', caminho: `${base}?modelo=atendimento` }]}
  {de}
  {onfecha}
/>
