<script lang="ts">
  import { tick } from 'svelte';
  import type { Falta } from '../acesso/tipos';
  import { ErroApi, recado } from '../nucleo/api';
  import { parado } from '../nucleo/parado.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { hora, saudacao } from '../nucleo/tempo';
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
  /** O dia de uma clínica qualquer, em cinco estantes: começo, tamanho e pasta. O âmbar é a hora de verdade. */
  const DIA = [
    [[2, 9, 1], [13, 6, 1], [21, 11, 1], [46, 8, 1], [57, 12, 1], [78, 9, 1]],
    [[5, 12, 2], [20, 8, 2], [31, 6, 2], [50, 11, 2], [66, 7, 2], [76, 13, 2]],
    [[0, 7, 3], [9, 10, 3], [24, 13, 3], [48, 6, 3], [57, 9, 3], [71, 11, 3], [86, 8, 3]],
    [[7, 8, 5], [18, 12, 5], [33, 5, 5], [52, 13, 5], [69, 6, 5], [82, 10, 5]],
    [[3, 6, 6], [12, 9, 6], [26, 11, 6], [47, 9, 6], [60, 6, 6], [70, 12, 6]],
  ] as const;
  const aberto = $derived(sessao.minuto >= 450 && sessao.minuto <= 1110);
  const agora = $derived(aberto ? ((sessao.minuto - 420) / 720) * 100 : sessao.minuto < 450 ? 0 : 100);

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
  <div class="marca linha sobe"><Logo t={30} /><strong>{clinica.nome}</strong></div>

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
      {#if indo}<span class="girando"><Icone nome="historia" t={18} /></span>Entrando{:else}Entrar{/if}
    </button>
  </form>
  {/if}
  <div class="dia" aria-hidden="true">
    <div class="estantes">
      {#each DIA as linha, i (i)}
        <div>{#each linha as [x, l, p], k (k)}<i class={{ foi: x + l < agora, vez: x <= agora && x + l >= agora }} style:left="{x}%" style:width="{l - 0.8}%" style:--p="var(--pasta-{p})" style:--i={i + k * 2}></i>{/each}</div>
      {/each}
      {#if aberto}<b style:left="{agora}%"><span>{hora(sessao.minuto)}</span></b>{/if}
    </div>
  </div>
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
    display: grid;
    grid-template: auto 1fr / minmax(420px, 5fr) 7fr;
    min-height: 100dvh;
    padding: 12px;
    background: #fff;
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
    margin: auto 0;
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
  /* A estante da clínica: o dia passa por trás de quem entra. */
  .dia {
    grid-area: 1 / 2 / 3 / 3;
    position: relative;
    overflow: hidden;
    border-radius: 18px;
    background: var(--cor-funda);
  }
  .estantes {
    position: absolute;
    inset: 0;
    display: grid;
    grid-template-rows: repeat(5, 1fr);
    gap: 14px;
    padding: 56px 0 14px;
  }
  .estantes > div {
    position: relative;
    border-top: 1px solid rgb(255 255 255 / 0.09);
  }
  i {
    position: absolute;
    inset-block: 14px 0;
    border-radius: 9px;
    background: linear-gradient(90deg, var(--p) 5px, transparent 5px), color-mix(in srgb, var(--p) 34%, #0d3f32);
    animation: chega 700ms calc(var(--i) * 38ms) var(--curva) backwards;
    transition: background-color 600ms, opacity 600ms;
  }
  /* Nome e motivo, só no gesto: ninguém aqui é de verdade. */
  i::before,
  i::after {
    content: '';
    position: absolute;
    left: 17px;
    top: 14px;
    width: min(62%, 74px);
    height: 6px;
    border-radius: 3px;
    background: rgb(255 255 255 / 0.3);
  }
  i::after {
    top: 27px;
    width: min(38%, 44px);
    background: rgb(255 255 255 / 0.14);
  }
  i.vez::before {
    background: var(--tinta);
  }
  i.vez::after {
    background: var(--linha-forte);
  }
  i.foi {
    background: rgb(255 255 255 / 0.05);
  }
  i.vez {
    background: linear-gradient(90deg, var(--p) 5px, transparent 5px), #fdfefd;
  }
  b {
    position: absolute;
    inset-block: 0;
    width: 2px;
    margin-left: -1px;
    background: var(--ambar);
    transition: left 1s var(--curva);
  }
  b span {
    position: absolute;
    top: 18px;
    left: 50%;
    padding: 2px 9px;
    border-radius: 7px;
    background: var(--ambar);
    color: var(--tinta);
    font-size: 14px;
    font-weight: 650;
    translate: -50% 0;
  }
  .entrou b {
    box-shadow: 0 0 0 200vmax var(--cor-funda);
    transition: box-shadow 620ms var(--curva);
  }
  @keyframes chega {
    from {
      opacity: 0;
      transform: scaleX(0.4);
      transform-origin: left;
    }
  }
  @media (max-width: 900px) {
    main {
      grid-template: auto auto 1fr / minmax(0, 1fr);
      padding: 0;
    }
    .marca {
      padding: 20px 24px;
    }
    .dia {
      grid-area: 2 / 1;
      height: 132px;
      margin: 0 12px;
      border-radius: var(--r-g);
    }
    .estantes {
      grid-template-rows: repeat(3, 1fr);
      gap: 6px;
      padding: 30px 0 8px;
    }
    .estantes > div:nth-child(n + 4) {
      display: none;
    }
    i {
      inset-block: 6px 0;
      border-radius: 5px;
    }
    i::before,
    i::after {
      display: none;
    }
    b span {
      top: 6px;
      font-size: 12px;
    }
    form {
      align-content: start;
      padding: 28px 0;
    }
  }
</style>
