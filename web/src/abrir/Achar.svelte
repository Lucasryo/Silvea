<script lang="ts">
  import { recado } from '../nucleo/api';
  import Gota from '../pecas/Gota.svelte';
  import { doSite, entradaDe, fotoDe, manda } from './dados';
  import { jaCriada } from './guarda';

  /** Quem já tem clínica e não lembra por onde entra. O endereço vai por e-mail, e a página nunca diz se o e-mail existe. */
  let email = $state(''), erro = $state(''), indo = $state(false), foi = $state('');
  const criada = jaCriada();
  const serve = $derived(/^\S+@\S+$/.test(email.trim()));
  async function pede(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (!serve || indo) return;
    indo = true;
    erro = '';
    try {
      await manda('achar', { email: email.trim() });
      foi = email.trim();
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<header><a class="marca" href={doSite()}><Gota t={24} /><b>silvea</b></a><a class="bt solto" href={doSite()}>Voltar ao site</a></header>
<main>
  <img src={fotoDe(null, true)} alt="" />
  <form class="cartao sobe" onsubmit={pede} novalidate aria-busy={indo}>
    {#if foi}
      <h1 role="status">Olhe a sua caixa de entrada</h1>
      <p class="apoio">Se {foi} entra em alguma clínica, o endereço dela chega em um minuto. Não chegou? Veja no spam, ou tente outro e-mail.</p>
      <button type="button" class="bt todo" onclick={() => { foi = ''; }}>Tentar outro e-mail</button>
    {:else}
      <h1>Achar a minha clínica</h1>
      <p class="apoio">Escreva o e-mail com que você entra. O endereço da clínica chega nele.</p>
      {#if criada}<a class="bt todo" href={entradaDe(criada.slug, null)}>Entrar na {criada.nome}</a>{/if}
      <label class="campo"><span>E-mail</span><input class="entrada" type="email" maxlength="200" autocomplete="username" autocapitalize="none" spellcheck="false" bind:value={email} /></label>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={!serve || indo}>{indo ? 'Mandando' : 'Mandar o endereço'}</button>
      <a class="bt solto" href="/abrir/">Ainda não tenho clínica</a>
    {/if}
  </form>
</main>

<style>
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 68px;
    padding: 0 clamp(18px, 3vw, 36px);
  }
  .marca {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 44px;
  }
  .marca b {
    font-size: 19px;
    font-weight: 650;
    letter-spacing: -0.03em;
  }
  main {
    position: relative;
    display: grid;
    place-items: center;
    min-height: calc(100dvh - 80px);
    margin: 0 12px 12px;
    padding: 16px;
    border-radius: 26px;
    overflow: hidden;
  }
  main > img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .cartao {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 14px;
    width: min(100%, 440px);
    padding: 32px 28px;
    border-radius: 24px;
    background: var(--papel, #fff);
    box-shadow: var(--sombra-alta);
  }
  h1 {
    font-family: Funnel, Inter, sans-serif;
    font-size: 30px;
    font-weight: 560;
    letter-spacing: -0.03em;
    line-height: 1.12;
  }
  p {
    overflow-wrap: anywhere;
  }
</style>
