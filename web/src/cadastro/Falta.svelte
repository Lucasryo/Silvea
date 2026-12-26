<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { cria } from '../interno/tarefas';
  import { le, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { lista, primeiro } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { faltaNoPapel, type FichaBase } from './campos';

  /**
   * O que falta na ficha para o papel sair completo. Avisa e deixa completar num toque; nunca trava quem está atendendo.
   * Quem não mexe em cadastro passa o pedido para a recepção, também num toque.
   */
  interface Props { paciente: Id; nome: string; /** "a receita", "o documento": entra na frase e na tarefa. */ papel: string; /** A tela já pergunta o CPF: aqui não se repete. */ semCpf?: boolean; /** Este papel não leva o endereço. */ semLugar?: boolean; onpronto?: () => void }
  const { paciente, nome, papel, semCpf = false, semLugar = false, onpronto }: Props = $props();
  let f = $state.raw<FichaBase | null>(null);
  let pop = $state.raw<Origem | null>(null);
  let pediu = $state(false);
  // Do animal, CPF e endereço são do tutor, e se completam no cartão dele.
  const vale = $derived(!pal.bicho && sessao.pode('VerFichaPaciente'));
  const busca = (): Promise<void> => le<FichaBase>(`/pacientes/${paciente}/ficha`).then((x) => void (f = x), () => {});
  $effect(() => void (vale && paciente && busca()));
  $effect(() => vigia(['paciente'], () => void (vale && busca())));
  const q = $derived.by(() => { const x = f ? faltaNoPapel(f) : { cpf: false, lugar: false }; return { ...x, cpf: x.cpf && !semCpf, lugar: x.lugar && !semLugar }; });
  const diz = $derived(lista([...(q.cpf ? ['CPF'] : []), ...(q.lugar ? ['endereço'] : [])]));
  async function pede(): Promise<void> {
    pediu = true;
    try {
      await cria({ texto: `Completar ${diz} de ${nome}, para ${papel}`, para_cargo: 'Recepcao', paciente_id: paciente });
      avisos.mostra('A recepção já tem a tarefa');
    } catch (e) {
      pediu = false;
      avisos.ruim(recado(e));
    }
  }
</script>

{#if diz}
  <p class="falta sobe"><span>Na ficha de {primeiro(nome)} falta {diz}.</span>
    {#if sessao.pode('EditarPaciente')}<button class="trecho" onclick={(e) => (pop = origemDe(e))}>Completar</button>
    {:else if !pal.sozinho && sessao.tem('recados')}{#if pediu}<span>Pedido à recepção.</span>{:else}<button class="trecho" onclick={pede}>Pedir à recepção</button>{/if}{/if}
  </p>
{/if}
{#if pop && f}{const de = $derived(pop)}{#await import('./PopCompleta.svelte') then { default: PopCompleta }}<PopCompleta id={paciente} {nome} ficha={f!} cpfFalta={q.cpf} lugarFalta={q.lugar} {de} onfecha={() => (pop = null)} onpronto={() => { void busca(); onpronto?.(); }} />{/await}{/if}

<style>
  .falta {
    display: flex;
    flex-wrap: wrap;
    gap: 0 8px;
    color: var(--tinta-2);
    font-size: 13px;
    line-height: 1.6;
  }
</style>
