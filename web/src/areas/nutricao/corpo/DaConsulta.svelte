<script lang="ts">
  import { le } from '../../../nucleo/api';
  import { sessao } from '../../../nucleo/sessao.svelte';
  import { partes } from '../../../nucleo/tempo';
  import type { Avaliacao } from '../../tipos';
  import CorpoMedido from './CorpoMedido.svelte';

  /** Junta a ficha que está sendo preenchida com o corpo: quem é a pessoa, o que foi medido antes e o que está no teclado. */
  interface Props { paciente: string; valores: Record<string, unknown>; antes: Avaliacao[]; foco: string | null; onfoca: (k: string) => void }
  const { paciente, valores, antes, foco, onfoca }: Props = $props();
  let pessoa = $state.raw<{ nascimento: string | null; sexo: string | null } | null>(null);
  $effect(() => {
    const id = paciente;
    pessoa = null;
    // Sem o sexo no cadastro o corpo ainda serve: fica no meio dos dois.
    void Promise.all([le<{ nascimento: string | null }>(`/pacientes/${id}`), le<{ sexo: string | null }>(`/pacientes/${id}/ficha`).catch(() => ({ sexo: null }))]).then(
      ([p, f]) => id === paciente && (pessoa = { nascimento: p.nascimento, sexo: f.sexo }),
      () => id === paciente && (pessoa = { nascimento: null, sexo: null }),
    );
  });
  const numeros = (v: Record<string, unknown>): Record<string, number> => Object.fromEntries(Object.entries(v).filter((x): x is [string, number] => typeof x[1] === 'number'));
  const agora = $derived(numeros(valores));
  const passado = $derived(antes.map((a) => ({ em: partes(a.quando, sessao.fuso).dia, valores: numeros(a.valores) })));
</script>

{#if pessoa}<CorpoMedido {pessoa} {agora} antes={passado} {foco} {onfoca} guarda={paciente} hoje={sessao.hoje} />{/if}
