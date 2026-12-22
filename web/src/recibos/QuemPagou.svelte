<script lang="ts">
  import { cpf } from '../pacientes/diz';
  import { cpfCerto } from './regra';
  import type { Pagador } from './tipos';

  /** Nome e CPF de quem pagou. Quem já pagou por esta pessoa vem pronto para tocar. */
  let { v = $bindable(), sugere = [], vale = $bindable(false) }: { v: { nome: string; cpf: string }; sugere?: Pagador[]; vale?: boolean } = $props();
  let saiu = $state(false);
  const ruim = $derived(v.cpf.trim() !== '' && !cpfCerto(v.cpf));
  $effect(() => {
    vale = v.nome.trim().length >= 3 && !ruim;
  });
</script>

{#if sugere.length}<div class="linha sugere" role="group" aria-label="Quem já pagou">{#each sugere as p (p.cpf ?? p.nome)}<button type="button" class="bt" aria-pressed={v.nome === p.nome} onclick={() => (v = { nome: p.nome, cpf: p.cpf ? cpf(p.cpf) : '' })}>{p.nome}</button>{/each}</div>{/if}
<label class="campo"><span>Quem pagou</span><input class="entrada" maxlength="160" autocomplete="off" data-foco bind:value={v.nome} /></label>
<label class="campo"><span>CPF</span><input class="entrada" inputmode="numeric" maxlength="14" autocomplete="off" aria-invalid={saiu && ruim ? 'true' : undefined} value={v.cpf} oninput={(e) => { v.cpf = cpf(e.currentTarget.value); e.currentTarget.value = v.cpf; saiu = false; }} onblur={() => (saiu = true)} />
  <small class={saiu && ruim ? 'erro' : 'apoio'}>{saiu && ruim ? 'Confira os números do CPF.' : v.cpf ? '' : 'Sem CPF, o recibo não serve para o imposto de renda.'}</small></label>

<style>
  .sugere {
    flex-wrap: wrap;
  }
  [aria-pressed='true'] {
    border-color: var(--cor);
    background: var(--suave);
    color: var(--tinta);
  }
</style>
