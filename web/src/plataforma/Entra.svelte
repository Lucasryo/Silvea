<script lang="ts">
  import { ErroApi, pede, recado } from '../nucleo/api';
  import type { Falta } from '../acesso/tipos';
  import Logo from '../pecas/Logo.svelte';
  const { onentrou }: { onentrou: () => Promise<void> } = $props();
  let email = $state('');
  let senha = $state('');
  let erro = $state('');
  let indo = $state(false);
  let espera = $state(0);
  let falta = $state.raw<Falta | null>(null);
  let campo = $state<HTMLInputElement>();
  $effect(() => {
    if (!espera) return;
    const t = setTimeout(() => espera--, 1000);
    return () => clearTimeout(t);
  });
  async function entra(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    indo = true;
    erro = '';
    try {
      falta = await pede<Falta>('POST', '/plataforma/entrar', { email, senha }, { publica: true });
      senha = '';
      indo = false;
    } catch (x) {
      if (x instanceof ErroApi && x.codigo === 'muitas_tentativas') espera = Math.max(5, x.segundos);
      else erro = recado(x);
      senha = '';
      indo = false;
      campo?.focus();
    }
  }
</script>

<main>
  {#if falta}
    <div class="fator">
      {#await import('../acesso/Fator.svelte') then { default: Fator }}
        <Fator veio={falta} base="/plataforma/entrar" de="Plataforma Silvea, {email}" onpassou={onentrou} onvolta={(r) => { falta = null; erro = r ?? ''; }} />
      {/await}
    </div>
  {:else}
  <form class="sobe" onsubmit={entra}>
    <Logo t={26} />
    <div><h1>Equipe Silvea</h1><p class="apoio">Clínicas, planos e convites. Nenhum dado de paciente chega até aqui.</p></div>
    <label class="campo"><span>E-mail</span><input class="entrada" type="email" autocomplete="username" required bind:value={email} /></label>
    <label class="campo"><span>Senha</span><input class="entrada" type="password" autocomplete="current-password" required bind:value={senha} bind:this={campo} /></label>
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    {#if espera}<p class="erro" role="alert">Muitas tentativas. Volte em {espera} segundos.</p>{/if}
    <button class="bt tinta todo" disabled={indo || espera > 0}>Entrar</button>
  </form>
  {/if}
</main>

<style>
  main {
    display: grid;
    place-items: center;
    min-height: 100dvh;
    padding: 24px;
  }
  .fator {
    width: min(400px, 100%);
  }
  form {
    display: grid;
    gap: 16px;
    width: min(360px, 100%);
  }
  h1 {
    margin-top: 14px;
    font-size: 22px;
  }
  .apoio {
    margin: 4px 0 8px;
  }
</style>
