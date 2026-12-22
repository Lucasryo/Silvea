<script lang="ts">
  import { tick } from 'svelte';
  import type { Falta } from '../acesso/tipos';
  import { ErroApi, recado } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { saudacao } from '../nucleo/tempo';
  import type { Clinica } from '../nucleo/tipos';
  import { destino } from '../nucleo/volta';
  import Gota from '../pecas/Gota.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Selo from '../pecas/Selo.svelte';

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
  /** O sol sobe a cada campo preenchido. */
  const sol = $derived(entrou ? -330 : falta ? (falta.falta === 'ligar' ? 60 : -95) : 90 - (/\S+@\S+\.\S+/.test(email) ? 60 : 0) - (senha.length > 5 ? 60 : 0));

  $effect(() => {
    if (!espera) return;
    const t = setTimeout(() => espera--, 1000);
    return () => clearTimeout(t);
  });

  function vai(): void {
    entrou = true;
    const parado = matchMedia('(prefers-reduced-motion: reduce)').matches;
    setTimeout(() => rota.vai(destino(volta), true), parado ? 0 : 620);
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
  <div class="cena" aria-hidden="true">
    <div class="sol" style:transform="translateY({sol}px)"></div>
    <svg class="onda atras" viewBox="0 0 2880 40" preserveAspectRatio="none"><path d="M0 20C120 0 240 0 360 20S600 40 720 20C840 0 960 0 1080 20S1320 40 1440 20C1560 0 1680 0 1800 20S2040 40 2160 20C2280 0 2400 0 2520 20S2760 40 2880 20V40H0Z" /></svg>
    <div class="mar">
      <svg class="onda" viewBox="0 0 2880 40" preserveAspectRatio="none"><path d="M0 20C120 0 240 0 360 20S600 40 720 20C840 0 960 0 1080 20S1320 40 1440 20C1560 0 1680 0 1800 20S2040 40 2160 20C2280 0 2400 0 2520 20S2760 40 2880 20V41H0Z" /></svg>
      <i style:--l="183px"></i><i style:--l="102px"></i><i style:--l="44px"></i>
    </div>
  </div>

  <div class="marca linha sobe"><Selo {clinica} t={44} /><strong>{clinica.nome}</strong></div>

  {#if falta}
    <div class="fator">
      {#await import('../acesso/Fator.svelte') then { default: Fator }}
        <Fator veio={falta} base="/entrar" de="{clinica.nome}, {email}" confia={falta.falta === 'codigo'} onpassou={async () => { await sessao.abre(); vai(); }} onvolta={async (r) => { falta = null; erro = r ?? ''; await tick(); campoSenha?.focus(); }} />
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
      {#if indo}<span class="girando"><Icone nome="historia" t={18} /></span>Entrando{:else}Entrar{/if}
    </button>
  </form>
  {/if}
  <footer class="linha"><Gota t={14} /> feito com silvea</footer>
</main>

{#if ajuda}
  <Pop titulo="Esqueceu a senha?" de={ajuda} onfecha={() => (ajuda = null)}>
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
    position: relative;
    display: flex;
    flex-direction: column;
    min-height: 100dvh;
    padding: 40px 96px 40px;
    overflow: hidden;
    isolation: isolate;
  }
  .marca {
    gap: 13px;
    font-size: 18px;
  }
  .fator {
    width: min(400px, 100%);
    margin: auto 0;
    padding: 32px 0 calc(15vh + 20px);
    transition: opacity 260ms;
  }
  .entrou .fator {
    opacity: 0;
  }
  form {
    display: grid;
    gap: 18px;
    width: min(400px, 100%);
    margin: auto 0;
    padding: 32px 0 calc(15vh + 20px);
    transition: opacity 260ms, transform 420ms var(--curva);
  }
  .entrou form,
  .entrou .marca,
  .entrou footer {
    opacity: 0;
    transform: translateY(-10px);
    transition: opacity 260ms, transform 420ms var(--curva);
  }
  h1 {
    font-size: 56px;
    line-height: 1.1;
  }
  .chama {
    margin: 8px 0 14px;
    color: var(--tinta-2);
    font-size: 17px;
  }
  .entrada {
    min-height: 56px;
  }
  .ajuda {
    margin: -12px 0;
    min-height: 44px;
    color: var(--link);
    font-size: 14px;
    font-weight: 600;
  }
  .com-olho {
    position: relative;
  }
  .com-olho input {
    padding-right: 56px;
  }
  .com-olho button {
    position: absolute;
    right: 6px;
    top: 6px;
    color: var(--tinta-2);
  }
  .erro {
    min-height: 22px;
    margin: -8px 0;
    font-size: 15px;
  }
  .pausa {
    color: var(--atencao);
  }
  .bt.todo {
    min-height: 56px;
    font-size: 16px;
  }
  footer {
    position: absolute;
    left: 96px;
    bottom: 40px;
    gap: 7px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .cena {
    position: absolute;
    inset: 0;
    z-index: -1;
    overflow: hidden;
  }
  .sol {
    position: absolute;
    left: 69%;
    bottom: calc(15vh - 270px);
    width: 418px;
    height: 418px;
    margin-left: -209px;
    border-radius: 50%;
    background: #f4d35e;
    transition: transform 900ms var(--curva);
  }
  .mar {
    position: absolute;
    inset: auto 0 0;
    height: 15vh;
    background: color-mix(in srgb, var(--cor) 20%, white);
  }
  .onda {
    position: absolute;
    left: 0;
    bottom: calc(100% - 1px);
    width: 200%;
    min-width: 2400px;
    height: 14px;
    fill: color-mix(in srgb, var(--cor) 20%, white);
    animation: vaga 26s linear infinite;
  }
  .atras {
    bottom: calc(15vh - 6px);
    height: 20px;
    fill: var(--suave);
    animation-duration: 38s;
    animation-direction: reverse;
  }
  .mar i {
    position: absolute;
    left: 69%;
    top: 20px;
    width: var(--l);
    height: 14px;
    margin-left: calc(var(--l) / -2);
    border-radius: 7px;
    background: #f4d35e;
    animation: brilha 5s ease-in-out infinite alternate;
  }
  .mar i:nth-of-type(2) {
    top: 48px;
    background: #fff;
    animation-delay: -1.6s;
  }
  .mar i:nth-of-type(3) {
    top: 76px;
    background: #fff;
    animation-delay: -3.1s;
  }
  @keyframes vaga {
    to {
      transform: translateX(-50%);
    }
  }
  @keyframes brilha {
    to {
      transform: scaleX(0.86);
    }
  }
  @media (max-width: 900px) {
    main {
      padding: 28px 24px;
    }
    footer {
      left: 24px;
      bottom: 22px;
    }
    h1 {
      font-size: 42px;
    }
    form {
      margin: 0;
      padding-top: 8vh;
    }
    .sol {
      width: 260px;
      height: 260px;
      margin-left: -130px;
      bottom: calc(15vh - 130px);
    }
    .mar i {
      scale: 0.7 1;
    }
  }
</style>
