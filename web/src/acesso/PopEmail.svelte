<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { ehErro, ErroApi, pede, recado } from '../nucleo/api';
  import { festa } from '../nucleo/avisos.svelte';
  import { presa } from '../nucleo/presa.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Chegando from './Chegando.svelte';
  import Seis from './Seis.svelte';

  /** A pessoa prova que o e-mail é dela. A senha vem antes do código: errar a senha não gasta mensagem. */
  const { de, onfecha }: { de: Origem; onfecha: () => void } = $props();
  const email = $derived(sessao.eu!.usuario.email);
  let senha = $state('');
  let mandou = $state(false);
  let erro = $state('');
  let indo = $state(false);
  const pausa = presa();
  async function manda(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (indo || pausa.falta || !senha) return;
    indo = true;
    erro = '';
    try {
      await pede('POST', '/eu/conferir', { senha });
      try {
        await pede('POST', '/eu/email/codigo');
      } catch (x) {
        // Fechou a janela e abriu de novo: o código que saiu há instantes continua valendo.
        if (!(x instanceof ErroApi && x.codigo === 'muitas_tentativas' && (x.segundos ?? 99) <= 60)) throw x;
      }
      mandou = true;
    } catch (x) {
      if (!pausa.pega(x)) erro = recado(x);
      if (ehErro(x, 'senha_errada')) senha = '';
    }
    indo = false;
  }
  async function confirma(codigo: string, fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      await pede('POST', '/eu/email/confirmar', { codigo, senha });
      const eu = sessao.eu!;
      sessao.eu = { ...eu, usuario: { ...eu.usuario, email_confirmado: true } };
      festa.mostra('E-mail confirmado', 'Se esquecer a senha, é por ele que você volta.');
      fecha();
    } catch (x) {
      if (!pausa.pega(x)) erro = recado(x);
      if (ehErro(x, 'codigo_vencido') || ehErro(x, 'senha_errada') || pausa.falta) mandou = false;
    }
    indo = false;
  }
</script>

<Pop capa="celular" titulo={mandou ? 'Escreva o código' : 'Confirme o seu e-mail'} sub={mandou ? `Mandamos para ${email}.` : 'É por ele que você volta se esquecer a senha.'} {de} largura={380} {onfecha}>
  {#snippet children(fecha)}
    {#if mandou}
      <div class="pilha">
        <Chegando assunto="O seu código da Silvea" {email} />
        <Seis rotulo="Os 6 números que chegaram" {indo} {erro} onmanda={(c) => confirma(c, fecha)} />
        <p class="apoio">O código vale por 15 minutos.</p>
      </div>
    {:else}
      <form class="pilha" onsubmit={manda}>
        <p class="para">{email}</p>
        <label class="campo"><span>A sua senha</span><input class="entrada" type="password" autocomplete="current-password" required maxlength="200" data-foco bind:value={senha} aria-invalid={erro ? 'true' : undefined} /></label>
        {#if pausa.falta}<p class="pausa" role="alert">Muitas tentativas. Espere {pausa.diz}.</p>{:else if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <button class="bt tinta todo" disabled={indo || pausa.falta > 0 || !senha}>{#if indo}<span class="girando"></span>Mandando{:else}Mandar o código{/if}</button>
        <p class="apoio">{pal.sozinho ? 'O e-mail está errado? Fale com a Silvea, em Ajuda.' : 'O e-mail está errado? Fale com quem cuida da equipe.'}</p>
      </form>
    {/if}
  {/snippet}
</Pop>

<style>
  .para {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .pausa {
    color: var(--atencao);
  }
</style>
