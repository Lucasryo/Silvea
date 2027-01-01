<script lang="ts">
  import { ehErro, pede, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Clinica } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import Logo from '../pecas/Logo.svelte';
  import { faltaNaSenha } from './senha';
  import type { Falta } from './tipos';

  /** O link do e-mail abre aqui. Guardou, entra pela porta de sempre: quem tem a segunda chave ainda passa por ela. */
  interface Props {
    clinica: Clinica;
    token: string;
    onentrou: () => void;
    /** De volta para a porta: com a segunda chave por passar, ou com o recado do que houve. */
    onporta: (v: { email: string; falta?: Falta; recado?: string }) => void;
  }
  const { clinica, token, onentrou, onporta }: Props = $props();
  let nova = $state('');
  let ver = $state(false);
  let erro = $state('');
  let indo = $state(false);
  const falta = $derived(faltaNaSenha(nova, '', '', [clinica.nome]));
  async function guarda(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (indo || falta) return;
    indo = true;
    erro = '';
    let email: string;
    try {
      email = (await pede<{ email: string }>('POST', '/entrar/nova-senha', { token, nova }, { publica: true })).email;
    } catch (x) {
      indo = false;
      if (ehErro(x, 'link_vencido')) return onporta({ email: '', recado: recado(x) });
      erro = recado(x);
      return;
    }
    try {
      const f = await sessao.entra(email, nova);
      if (f) onporta({ email, falta: f });
      else onentrou();
    } catch {
      onporta({ email, recado: 'A senha nova já vale. Entre com ela.' });
    }
  }
</script>

<main>
  <div class="marca linha sobe"><Logo t={30} /><strong>{clinica.nome}</strong></div>
  <form onsubmit={guarda} novalidate>
    <div class="sobe" style:--i="1"><h1>Escolha a sua senha nova.</h1><p class="chama">Ao guardar, você sai de todos os outros aparelhos.</p></div>
    <div class="campo sobe" style:--i="2">
      <label class="rotulo" for="nova">Senha nova</label>
      <div class="com-olho">
        <!-- svelte-ignore a11y_autofocus -->
        <input id="nova" class="entrada" type={ver ? 'text' : 'password'} autocomplete="new-password" maxlength="200" autofocus bind:value={nova} aria-describedby="falta-nova" />
        <button type="button" class="bt solto so" aria-label="Mostrar a senha" aria-pressed={ver} onclick={() => (ver = !ver)}><Icone nome="olho" /></button>
      </div>
      <small id="falta-nova" class={['apoio', { ok: !falta }]}>{falta || 'Está boa.'}</small>
    </div>
    <p class="erro" role="alert">{erro}</p>
    <button class="bt tinta todo sobe" style:--i="3" disabled={indo || Boolean(falta)}>{#if indo}<span class="girando"></span>Guardando{:else}Guardar e entrar{/if}</button>
  </form>
</main>

<style>
  main {
    display: grid;
    grid-template-rows: auto 1fr;
    min-height: 100dvh;
    background: var(--papel);
  }
  .marca {
    gap: 12px;
    padding: 24px 28px;
    color: var(--tinta-2);
    font-size: 14px;
  }
  .marca strong {
    padding-left: 12px;
    border-left: 1px solid var(--linha-forte);
    font-weight: 500;
  }
  form {
    display: grid;
    align-content: center;
    gap: 18px;
    width: min(368px, 100% - 48px);
    margin: 0 auto;
    padding-bottom: 12vh;
  }
  h1 {
    font-size: 28px;
    line-height: 1.15;
  }
  .chama {
    margin: 6px 0 12px;
    color: var(--tinta-2);
    font-size: 15px;
  }
  .entrada,
  .bt.todo {
    min-height: 44px;
  }
  .com-olho {
    position: relative;
  }
  .com-olho input {
    padding-right: 52px;
  }
  .com-olho button {
    position: absolute;
    inset-block: 0;
    right: 5px;
    margin-block: auto;
    color: var(--tinta-2);
  }
  small.ok {
    color: var(--feito);
  }
  .erro {
    min-height: 22px;
    margin: -8px 0;
    font-size: 14px;
  }
  @media (max-width: 900px) {
    form {
      align-content: start;
      padding: 40px 0;
    }
  }
</style>
