<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { cep } from '../cadastro/campos';
  import Cidade from '../cadastro/Cidade.svelte';
  import { leEndereco } from '../cadastro/endereco';
  import { le } from '../nucleo/api';
  import { telefone } from '../pacientes/diz';
  import { documento, documentoCerto, ehEmpresa, ufDo } from './regra';
  import type { Tomador } from './tipos';

  /** Para quem é a nota. Pessoa pede nome e CPF. Empresa pede também o endereço, que se cola numa linha só. */
  let { valor, t = $bindable(null) }: { valor: Tomador | null; t: Tomador | null } = $props();
  const c = $state(untrack(() => ({ nome: valor?.nome ?? '', documento: valor ? documento(valor.documento) : '', email: valor?.email ?? '', telefone: valor?.telefone ? telefone(valor.telefone) : '' })));
  const e = $state<Record<string, string>>(untrack(() => ({ rua: '', numero: '', complemento: '', bairro: '', cidade: '', uf: '', ibge: '', ...valor?.endereco, cep: valor?.endereco ? cep(valor.endereco.cep) : '' })));
  let comLugar = $state(untrack(() => Boolean(valor?.endereco)));
  let linha = $state('');
  let saiu = $state(false);
  const empresa = $derived(ehEmpresa(c.documento));
  const mostra = $derived(empresa || comLugar);
  const ruim = $derived(c.documento.trim() !== '' && !documentoCerto(c.documento));
  // A nota guarda só o código da cidade. O nome vem da lista do estado, para a pessoa conferir lendo.
  let achou = $state(untrack(() => !e.ibge));
  onMount(() => {
    if (achou) return;
    const uf = ufDo(e.ibge!);
    void le<{ itens: { ibge: string; nome: string }[] }>(`/municipios?uf=${uf}`).then((l) => {
      const m = l.itens.find((x) => x.ibge === e.ibge);
      if (m) [e.cidade, e.uf] = [m.nome, uf];
    }, () => {}).finally(() => (achou = true));
  });
  const inteiro = $derived(['rua', 'numero', 'bairro', 'ibge'].every((k) => e[k]!.trim()) && e.cep!.replace(/\D/g, '').length === 8);
  $effect(() => {
    const certo = c.nome.trim().length >= 3 && documentoCerto(c.documento) && (!mostra || inteiro);
    t = certo
      ? {
          nome: c.nome.trim(),
          documento: c.documento.replace(/[^0-9a-z]/gi, ''),
          ...(c.email.trim() && { email: c.email.trim() }),
          ...(c.telefone.trim() && { telefone: c.telefone.replace(/\D/g, '') }),
          ...(mostra && { endereco: { ibge: e.ibge!, cep: e.cep!.replace(/\D/g, ''), rua: e.rua!.trim(), numero: e.numero!.trim(), bairro: e.bairro!.trim(), ...(e.complemento!.trim() && { complemento: e.complemento!.trim() }) } }),
        }
      : null;
  });
  function espalha(): void {
    const l = leEndereco(linha);
    for (const [k, v] of Object.entries(l)) e[k] = k === 'cep' ? cep(v) : v;
  }
</script>

<div class="grade">
  <label class="campo larga"><span>Para quem é a nota</span><input class="entrada" maxlength="160" autocomplete="off" data-foco={!valor || undefined} bind:value={c.nome} /></label>
  <label class="campo larga"><span>CPF ou CNPJ</span><input class="entrada" maxlength="18" autocomplete="off" data-foco={Boolean(valor && !valor.documento) || undefined} aria-invalid={saiu && ruim ? 'true' : undefined} value={c.documento} oninput={(x) => { c.documento = documento(x.currentTarget.value.replace(/[^0-9a-z]/gi, '').toUpperCase()); x.currentTarget.value = c.documento; saiu = false; }} onblur={() => (saiu = true)} />{#if saiu && ruim}<small class="erro">Confira os números.</small>{/if}</label>
  {#if mostra}
    <label class="campo larga"><span>{empresa ? 'Endereço da empresa, numa linha' : 'Endereço, numa linha'}</span><input class="entrada" autocomplete="off" placeholder="Rua, número, bairro, cidade, estado e CEP" bind:value={linha} oninput={espalha} /></label>
    <label class="campo"><span>Rua</span><input class="entrada" maxlength="160" autocomplete="off" bind:value={e.rua} /></label>
    <label class="campo"><span>Número</span><input class="entrada" maxlength="20" autocomplete="off" bind:value={e.numero} /></label>
    <label class="campo"><span>Bairro</span><input class="entrada" maxlength="60" autocomplete="off" bind:value={e.bairro} /></label>
    <label class="campo"><span>Complemento</span><input class="entrada" maxlength="80" autocomplete="off" bind:value={e.complemento} /></label>
    <div class="cidade">{#if achou}<Cidade v={e} falta={!e.ibge} />{/if}</div>
    <label class="campo"><span>CEP</span><input class="entrada" inputmode="numeric" autocomplete="off" value={e.cep} oninput={(x) => { e.cep = cep(x.currentTarget.value); x.currentTarget.value = e.cep; }} /></label>
  {/if}
  {#if !empresa}<button type="button" class="bt link larga" onclick={() => (comLugar = !comLugar)}>{comLugar ? 'Tirar o endereço' : 'Pôr o endereço'}</button>{/if}
  <label class="campo"><span>E-mail</span><input class="entrada" type="email" maxlength="80" autocomplete="off" bind:value={c.email} /></label>
  <label class="campo"><span>Telefone</span><input class="entrada" inputmode="tel" autocomplete="off" value={c.telefone} oninput={(x) => { c.telefone = telefone(x.currentTarget.value); x.currentTarget.value = c.telefone; }} /></label>
</div>

<style>
  .grade {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .grade > * {
    align-content: start;
    min-width: 0;
  }
  .larga,
  .cidade {
    grid-column: 1 / -1;
  }
  .bt.link {
    justify-self: start;
  }
</style>
