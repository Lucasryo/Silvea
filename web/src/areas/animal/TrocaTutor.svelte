<script lang="ts">
  import { pede, recado } from '../../nucleo/api';
  import type { Animal, Tutor } from '../tipos';
  import AchaTutor from './AchaTutor.svelte';

  const { a, onpronto }: { a: Animal; onpronto: () => void } = $props();
  let t = $state.raw<Tutor | null>(null);
  let motivo = $state('');
  let erro = $state('');
  let indo = $state(false);
  async function troca(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (!t) return void (erro = 'Escolha o novo tutor.');
    if (motivo.trim().length < 3) return void (erro = 'Diga por que trocou.');
    indo = true;
    try {
      await pede('POST', `/pacientes/${a.paciente_id}/animal/tutor`, { tutor_id: t.id, motivo: motivo.trim(), versao: a.versao });
      onpronto();
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<form class="pilha" onsubmit={troca}>
  <AchaTutor escolhido={t} onescolhe={(x) => (t = x)} fora={a.tutor.id} />
  <label class="campo"><span>Por quê</span><input class="entrada" bind:value={motivo} maxlength="300" placeholder="Foi adotado, mudou de casa" autocomplete="off" /></label>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  <button class="bt tinta todo" disabled={indo}>Trocar</button>
  <p class="miudo">O prontuário vai junto. Confirmação e cobrança passam para o telefone do novo tutor.</p>
</form>
