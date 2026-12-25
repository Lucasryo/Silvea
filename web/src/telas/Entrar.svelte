<script lang="ts">
  import { diz, noAndroid } from '../nucleo/noapp';
  import { tick } from 'svelte';
  import type { Falta } from '../acesso/tipos';
  import { ErroApi, recado } from '../nucleo/api';
  import { parado } from '../nucleo/parado.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { saudacao } from '../nucleo/tempo';
  import type { Clinica } from '../nucleo/tipos';
  import { destino } from '../nucleo/volta';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Logo from '../pecas/Logo.svelte';

  const { clinica }: { clinica: Clinica } = $props();
  let email = $state('');
  let senha = $state('');
  let ve = $state(false);
  let erro = $state('');
  let indo = $state(false);
  let entrou = $state(false);
  let espera = $state(0);
  let ajuda = $state<Origem | null>(null);
  let falta = $state.raw<Falta | null>(null);
  let campoEmail = $state<HTMLInputElement>();
  let campoSenha = $state<HTMLInputElement>();

  const oi = $derived(saudacao(sessao.minuto));
  const apoio = $derived(
    { 'Bom dia': 'Entre e veja como a clínica amanheceu.', 'Boa tarde': 'Entre e veja como está o dia.', 'Boa noite': 'Entre e deixe o amanhã pronto.' }[oi],
  );
  const volta = $derived(rota.parametros.get('volta'));

  $effect(() => {
    if (!espera) return;
    const t = setTimeout(() => espera--, 1000);
    return () => clearTimeout(t);
  });

  function vai(): void {
    entrou = true;
    const parado = matchMedia('(prefers-reduced-motion: reduce)').matches;
    setTimeout(() => rota.vai(destino(volta), true), parado ? 0 : 260);
  }
  async function entra(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (indo || espera) return;
    erro = '';
    if (!email.trim()) {
      erro = 'Escreva o seu e-mail.';
      return campoEmail?.focus();
    }
    if (!senha) {
      erro = 'Escreva a sua senha.';
      return campoSenha?.focus();
    }
    indo = true;
    try {
      falta = await sessao.entra(email, senha);
      senha = '';
      indo = false;
      if (!falta) vai();
    } catch (x) {
      indo = false;
      if (x instanceof ErroApi && x.codigo === 'muitas_tentativas') espera = Math.max(5, x.segundos);
      else erro = recado(x);
      senha = '';
      campoSenha?.focus();
    }
  }
</script>

<main class={{ entrou }}>
  <div class="marca linha sobe"><Logo t={30} /><strong>{clinica.nome}</strong>{#if noAndroid}<button type="button" class="bt solto" onclick={() => diz({ t: 'outraClinica' })}>Outra clínica</button>{/if}</div>

  {#if falta}
    <div class="fator">
      {#await import('../acesso/Fator.svelte') then { default: Fator }}
        <Fator veio={falta} base="/entrar" de="{clinica.nome}, {email}" confia={falta.falta === 'codigo'} onpassou={async () => { parado.entrou(); await sessao.abre(); vai(); }} onvolta={async (r) => { falta = null; erro = r ?? ''; await tick(); campoSenha?.focus(); }} />
      {/await}
    </div>
  {:else}
  <form onsubmit={entra} novalidate>
    <div class="sobe" style:--i="1">
      <h1>{espera ? 'Uma pausa.' : `${oi}.`}</h1>
      <p class="chama">{volta && !espera ? 'Entre de novo para voltar para onde estava.' : apoio}</p>
    </div>
    <label class="campo sobe" style:--i="2">
      <span>E-mail</span>
      <!-- svelte-ignore a11y_autofocus -->
      <input bind:this={campoEmail} class="entrada" type="email" autocomplete="username" autocapitalize="none" spellcheck="false" autofocus bind:value={email} aria-describedby="recado" />
    </label>
    <div class="campo sobe" style:--i="3">
      <div class="linha larga">
        <label class="rotulo" for="senha">Senha</label>
        <button type="button" class="ajuda" onclick={(e) => (ajuda = origemDe(e))}>Esqueci a senha</button>
      </div>
      <div class="com-olho">
        <input bind:this={campoSenha} id="senha" class="entrada" type={ve ? 'text' : 'password'} autocomplete="current-password" bind:value={senha} aria-invalid={erro ? 'true' : undefined} aria-describedby="recado" />
        <button type="button" class="bt solto so" aria-label="Mostrar a senha" aria-pressed={ve} onclick={() => (ve = !ve)}><Icone nome="olho" /></button>
      </div>
    </div>
    <p id="recado" class={['erro', { pausa: espera }]} role="alert">
      {#if espera}Muitas tentativas. Tente de novo em {espera}
        {espera === 1 ? 'segundo' : 'segundos'}.{:else}{erro}{/if}
    </p>
    <button class="bt tinta todo sobe" style:--i="4" disabled={indo || espera > 0}>
      {#if indo}<span class="girando"></span>Entrando{:else}Entrar{/if}
    </button>
  </form>
  {/if}
</main>

{#if ajuda}
  <Pop capa="aviso" titulo="Esqueceu a senha?" de={ajuda} onfecha={() => (ajuda = null)}>
    {#snippet children(fecha)}
      <div class="pilha">
        <p>Fale com a gerência da {clinica.nome}. Só quem cuida da equipe cria uma senha nova para você.</p>
        <p class="apoio">Ninguém da clínica precisa saber a sua senha antiga. Se alguém pedir, não passe.</p>
        <button class="bt tinta todo" data-foco onclick={fecha}>Entendi</button>
      </div>
    {/snippet}
  </Pop>
{/if}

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
  .fator {
    width: min(400px, 100%);
    margin: auto;
    padding: 32px 0 calc(15vh + 20px);
    transition: opacity 260ms;
  }
  .entrou .fator {
    opacity: 0;
  }
  form {
    display: grid;
    align-content: center;
    gap: 18px;
    width: min(368px, 100% - 48px);
    margin: 0 auto;
    padding-bottom: 12vh;
  }
  form,
  .marca {
    transition: opacity 260ms, transform 420ms var(--curva);
  }
  .entrou form,
  .entrou .marca {
    opacity: 0;
    transform: translateY(-10px);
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
  .entrada {
    min-height: 44px;
  }
  .ajuda {
    margin: -12px 0;
    min-height: var(--alvo);
    color: var(--link);
    font-size: 13px;
    font-weight: 550;
  }
  .com-olho {
    position: relative;
  }
  .com-olho input {
    padding-right: 52px;
  }
  .com-olho button {
    position: absolute;
    right: 5px;
    top: 5px;
    color: var(--tinta-2);
  }
  .erro {
    min-height: 22px;
    margin: -8px 0;
    font-size: 14px;
  }
  .pausa {
    color: var(--atencao);
  }
  .bt.todo {
    min-height: 44px;
  }
  @media (max-width: 900px) {
    form {
      align-content: start;
      padding: 40px 0;
    }
  }
</style>
