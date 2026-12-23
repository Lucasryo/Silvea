<script lang="ts">
  import { pede, recado } from '../../nucleo/api';
  import { sessao } from '../../nucleo/sessao.svelte';
  import type { Tutor } from '../tipos';

  const { t, onpronto }: { t: Tutor; onpronto: () => void } = $props();
  // svelte-ignore state_referenced_locally
  let v = $state({ nome: t.nome, telefone: t.telefone ?? '', cpf: t.cpf ?? '', email: t.email ?? '', endereco: t.endereco ?? '' });
  let erro = $state('');
  let indo = $state(false);
  const pode = sessao.pode('EditarPaciente');
  const CAMPOS = [['nome', 'Nome completo'], ['telefone', 'Telefone'], ['cpf', 'CPF, para a nota'], ['email', 'E-mail'], ['endereco', 'Endereço']] as const;
  async function guarda(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (!v.nome.trim()) return void (erro = 'O nome não pode ficar em branco.');
    indo = true;
    try {
      await pede('PATCH', `/tutores/${t.id}`, { versao: t.versao, nome: v.nome.trim(), telefone: v.telefone.trim() || null, cpf: v.cpf.trim() || null, email: v.email.trim() || null, endereco: v.endereco.trim() || null });
      onpronto();
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<form class="pilha" onsubmit={guarda}>
  {#each CAMPOS as [k, r] (k)}<label class="campo"><span>{r}</span><input class="entrada" bind:value={v[k]} readonly={!pode} autocomplete="off" maxlength="240" /></label>{/each}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#if pode}<button class="bt tinta todo" disabled={indo}>Guardar</button>{/if}
</form>
