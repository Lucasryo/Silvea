<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { pede, recado } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import type { Paciente } from '../nucleo/tipos';

  /** Ficha nova com o mínimo. O resto a recepção completa depois. */
  const { nome: comeco = '', onpronto }: { nome?: string; onpronto: (p: Paciente) => void } = $props();
  // svelte-ignore state_referenced_locally
  let nome = $state(comeco);
  let nascimento = $state('');
  let telefone = $state('');
  let convenio = $state('');
  let erro = $state('');
  let indo = $state(false);
  // O mesmo id em toda tentativa: apertar duas vezes não cria duas fichas.
  const id = uuid7();

  async function salva(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (nome.trim().length < 3) return void (erro = 'Escreva o nome completo.');
    indo = true;
    erro = '';
    try {
      onpronto(await pede<Paciente>('POST', '/pacientes', { id, nome: nome.trim(), nascimento: nascimento || null, telefone: telefone.trim() || null, convenio: convenio.trim() || null }, { repete: true }));
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

{#if pal.bicho}{#await import('../areas/animal/NovoAnimal.svelte') then { default: NovoAnimal }}<NovoAnimal nome={comeco} {onpronto} />{/await}
{:else}<form class="pilha" onsubmit={salva}>
  <label class="campo"><span>Nome completo</span><input class="entrada" bind:value={nome} autocomplete="off" data-foco aria-invalid={erro ? 'true' : undefined} /></label>
  <div class="dois">
    <label class="campo"><span>Nascimento</span><input class="entrada" type="date" bind:value={nascimento} /></label>
    <label class="campo"><span>Telefone</span><input class="entrada" type="tel" bind:value={telefone} autocomplete="off" placeholder="(11) 90000-0000" /></label>
  </div>
  <label class="campo"><span>Convênio</span><input class="entrada" bind:value={convenio} autocomplete="off" placeholder="Em branco é particular" /></label>
  <p class="erro" role="alert">{erro}</p>
  <button class="bt tinta todo" disabled={indo}>Criar a ficha</button>
</form>{/if}

<style>
  .dois {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .erro:empty {
    display: none;
  }
</style>
