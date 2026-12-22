<script lang="ts">
  import { onMount } from 'svelte';
  import { ehErro, ErroApi, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { primeiro } from '../nucleo/texto';
  import type { Eu } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import Logo from '../pecas/Logo.svelte';
  import { faltaNaSenha } from './senha';

  /**
   * A senha que outra pessoa deu serve só para chegar até aqui. Nada da clínica abre antes de a pessoa escolher a dela.
   * Quem acabou de entrar não escreve a mesma senha outra vez.
   */
  const { eu }: { eu: Eu } = $props();
  const recebida = sessao.recebida;
  let atual = $state(recebida);
  let nova = $state('');
  let ver = $state(false);
  let erro = $state('');
  let naAtual = $state(false);
  let pedeAtual = $state(!recebida);
  let indo = $state(false);
  let espera = $state(0);
  let campoAtual = $state<HTMLInputElement>();
  let campoNova: HTMLInputElement;
  const falta = $derived(faltaNaSenha(nova, atual, eu.usuario.email));
  onMount(() => (campoAtual ?? campoNova).focus());
  $effect(() => {
    if (!espera) return;
    const t = setTimeout(() => espera--, 1000);
    return () => clearTimeout(t);
  });
  async function guarda(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (indo || espera || falta || !atual) return;
    indo = true;
    erro = '';
    naAtual = false;
    try {
      await pede('PUT', '/eu/senha', { atual, nova });
      await sessao.abre();
      avisos.mostra('Pronto. Só você sabe esta senha.');
    } catch (x) {
      if (x instanceof ErroApi && x.codigo === 'muitas_tentativas') espera = Math.max(5, x.segundos);
      else if (!ehErro(x, 'senha_errada')) erro = recado(x);
      else {
        // A gerência deu outra enquanto esta tela estava aberta: agora é preciso escrever.
        naAtual = pedeAtual = true;
        atual = '';
        setTimeout(() => campoAtual?.focus());
      }
    }
    indo = false;
  }
</script>

<main>
  <header class="linha"><Logo t={30} /><strong>{eu.clinica.nome}</strong><span class="cresce"></span><button class="bt solto" onclick={() => sessao.sai()}><Icone nome="sair" t={16} />Sair</button></header>
  <form onsubmit={guarda} novalidate>
    <div class="sobe"><h1>{primeiro(eu.usuario.nome)}, escolha a sua senha.</h1>
      <p class="chama">Quem cuida da equipe conhece a que você recebeu. A partir daqui, só você sabe.</p></div>
    <input class="so-leitor" type="email" autocomplete="username" value={eu.usuario.email} readonly tabindex="-1" aria-hidden="true" />
    {#if pedeAtual}<label class="campo sobe" style:--i="1"><span>A senha que você recebeu</span><input bind:this={campoAtual} class="entrada" type={ver ? 'text' : 'password'} autocomplete="current-password" bind:value={atual} aria-invalid={naAtual ? 'true' : undefined} aria-describedby={naAtual ? 'erro-atual' : undefined} />{#if naAtual}<small id="erro-atual" class="erro" role="alert">Não é esta. Confira com quem entregou.</small>{/if}</label>{/if}
    <div class="campo sobe" style:--i="2">
      <label class="rotulo" for="nova">Senha nova</label>
      <div class="com-olho">
        <input bind:this={campoNova} id="nova" class="entrada" type={ver ? 'text' : 'password'} autocomplete="new-password" maxlength="200" bind:value={nova} aria-describedby="falta-nova" />
        <button type="button" class="bt solto so" aria-label="Mostrar a senha" aria-pressed={ver} onclick={() => (ver = !ver)}><Icone nome="olho" /></button>
      </div>
      <small id="falta-nova" class={['apoio', { ok: !falta }]}>{falta || 'Está boa.'}</small>
    </div>
    <p id="erro-propria" class={['erro', { pausa: espera }]} role="alert">{espera ? `Muitas tentativas. Tente de novo em ${espera} ${espera === 1 ? 'segundo' : 'segundos'}.` : erro}</p>
    <button class="bt tinta todo sobe" style:--i="3" disabled={indo || espera > 0 || Boolean(falta) || !atual}>{indo ? 'Guardando' : 'Guardar e entrar'}</button>
  </form>
</main>

<style>
  main {
    display: grid;
    grid-template-rows: auto 1fr;
    min-height: 100dvh;
    background: #fff;
  }
  header {
    gap: 12px;
    padding: 24px 28px;
    color: var(--tinta-2);
    font-size: 14px;
  }
  strong {
    padding-left: 12px;
    border-left: 1px solid var(--linha-forte);
    font-weight: 500;
  }
  form {
    display: grid;
    align-content: center;
    gap: 18px;
    width: min(400px, 100% - 48px);
    margin: 0 auto;
    padding-bottom: 14vh;
  }
  h1 {
    font-size: 26px;
    line-height: 1.2;
  }
  .chama {
    margin: 8px 0 6px;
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
  p.erro {
    min-height: 22px;
    margin: -8px 0;
    font-size: 14px;
  }
  .pausa {
    color: var(--atencao);
  }
  @media (max-width: 560px) {
    header {
      padding: 16px 20px;
    }
    form {
      align-content: start;
      padding: 28px 0;
    }
  }
</style>
