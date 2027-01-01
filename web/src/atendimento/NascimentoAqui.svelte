<script lang="ts">
  import type { FichaBase } from '../cadastro/campos';
  import { grava } from '../cadastro/grava';
  import { ehErro, le, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { primeiro } from '../nucleo/texto';
  import type { Id, Paciente } from '../nucleo/tipos';

  /** Sem a data de nascimento, o link não abre. Ela entra aqui mesmo, e o que a pessoa fazia segue de onde parou. */
  interface Props { paciente: Id; nome: string; onpronto: () => void }
  const { paciente, nome, onpronto }: Props = $props();
  let dia = $state('');
  let indo = $state(false);
  let erro = $state('');
  async function guarda(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (indo || !dia) return;
    indo = true;
    erro = '';
    try {
      const p = await le<Paciente>(`/pacientes/${paciente}`);
      await grava(`/pacientes/${paciente}`, p as unknown as FichaBase, { nascimento: dia });
      onpronto();
    } catch (x) {
      erro = ehErro(x, 'versao_antiga') ? 'Outra pessoa mudou isto agora. Confira na ficha.' : recado(x);
    }
    indo = false;
  }
</script>

<form class="pilha sobe" onsubmit={guarda}>
  <p class="apoio">Falta a data de nascimento de {primeiro(nome)}: é ela que abre o link no celular.</p>
  <label class="campo"><span>Nasceu em</span><input class="entrada" type="date" min="1900-01-01" max={sessao.hoje} required data-foco bind:value={dia} /></label>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  <button class="bt tinta todo" disabled={indo || !dia}>{#if indo}<span class="girando"></span>{/if}Guardar e criar o link</button>
</form>
