<script lang="ts">
  import { pede, recado } from '../nucleo/api';
  import { presa } from '../nucleo/presa.svelte';
  import Chegando from './Chegando.svelte';

  /** Quem esqueceu pede o link. A resposta é a mesma para qualquer e-mail: a tela não conta quem trabalha aqui. */
  const { email: veio }: { email: string } = $props();
  // svelte-ignore state_referenced_locally
  let email = $state(veio);
  let foi = $state('');
  let erro = $state('');
  let indo = $state(false);
  const pausa = presa();
  async function manda(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (indo || pausa.falta) return;
    indo = true;
    erro = '';
    try {
      await pede('POST', '/entrar/esqueci', { email: email.trim() }, { publica: true });
      foi = email.trim();
    } catch (x) {
      if (!pausa.pega(x)) erro = recado(x);
    }
    indo = false;
  }
</script>

{#if foi}
  <div class="pilha" role="status">
    <p>Se <b>{foi}</b> foi confirmado nesta clínica, o link está a caminho. Ele vale por 30 minutos e serve uma vez.</p>
    <Chegando assunto="Escolha uma senha nova" email={foi} />
    <p class="apoio">Não chegou? O link só vai para o e-mail que você confirmou em Minha conta. Sem isso, quem cuida da equipe cria uma senha para você.</p>
    <button type="button" class="bt link" onclick={() => (foi = '')}>Usar outro e-mail</button>
  </div>
{:else}
  <form class="pilha" onsubmit={manda}>
    <p>Mandamos um link para você escolher outra.</p>
    <label class="campo"><span>O seu e-mail</span><input class="entrada" type="email" required maxlength="200" autocomplete="username" autocapitalize="none" spellcheck="false" data-foco bind:value={email} aria-describedby="recado-link" /></label>
    <p id="recado-link" class={['erro', { pausa: pausa.falta }]} role="alert">{pausa.falta ? `Muitos pedidos. Espere ${pausa.diz}.` : erro}</p>
    <button class="bt tinta todo" disabled={indo || pausa.falta > 0}>{#if indo}<span class="girando"></span>Mandando{:else}Mandar o link{/if}</button>
  </form>
{/if}

<style>
  b {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .erro:empty {
    display: none;
  }
  .pausa {
    color: var(--atencao);
  }
  .bt.link {
    justify-self: start;
    margin: -6px 0 -6px -10px;
  }
</style>
