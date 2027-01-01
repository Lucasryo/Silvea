<script lang="ts">
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { prova } from '../nucleo/prova.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { faltaNaSenha } from './senha';

  /** Trocar PIN ou senha. Sempre com a senha de agora: o computador do balcão pode estar aberto. */
  const { que, de, onfecha }: { que: 'pin' | 'senha'; de: Origem; onfecha: () => void } = $props();
  let atual = $state('');
  let novo = $state('');
  let antigo = $state('');
  /** Provou de outro jeito que é ela: o PIN antigo não é mais pedido. */
  let provou = $state(false);
  let ver = $state(false);
  let erro = $state('');
  let ondeErro = $state<'atual' | 'novo'>('novo');
  let indo = $state(false);
  const pin = $derived(que === 'pin');
  // svelte-ignore state_referenced_locally
  const primeiro = que === 'pin' && sessao.eu?.usuario.tem_pin === false;
  const pedeAntigo = $derived(pin && !primeiro && !provou);
  /** O que falta, dito enquanto se escreve. */
  const falta = $derived(pin ? (/^\d{4,6}$/.test(novo) ? (/^(\d)\1+$/.test(novo) || '0123456789876543210'.includes(novo) ? 'Fácil de adivinhar. Evite repetir ou seguir a ordem.' : '') : 'De 4 a 6 números.') : faltaNaSenha(novo, atual, sessao.eu!.usuario.email, [sessao.eu!.usuario.nome, sessao.eu!.clinica.nome]));
  async function manda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (falta || (pedeAntigo && !antigo)) return;
    indo = true;
    erro = '';
    try {
      await pede('PUT', pin ? '/eu/pin' : '/eu/senha', pin ? { senha: atual, pin: novo, pin_antigo: antigo || undefined } : { atual, nova: novo });
      if (pin && sessao.eu) sessao.eu = { ...sessao.eu, usuario: { ...sessao.eu.usuario, tem_pin: true }, prova: null };
      festa.mostra(pin ? 'PIN pronto' : 'Senha trocada', pin ? 'É ele que assina e confirma por você.' : 'Os seus outros aparelhos saíram.');
      if (!primeiro) avisos.mostra(pin ? 'O PIN novo já vale.' : 'A senha nova já vale.');
      fecha();
    } catch (x) {
      ondeErro = ehErro(x, 'senha_errada') ? 'atual' : 'novo';
      erro = recado(x);
      if (ondeErro === 'atual') atual = '';
    }
    indo = false;
  }
</script>

<Pop capa="assina" titulo={primeiro ? 'Crie o seu PIN' : pin ? 'PIN novo' : 'Senha nova'} sub={pin ? 'O número que assina e confirma por você.' : 'Trocar tira você dos outros aparelhos.'} {de} largura={360} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => manda(e, fecha)}>
      <label class="campo"><span>A sua senha de agora</span><input class="entrada" type={ver ? 'text' : 'password'} autocomplete="current-password" required data-foco aria-invalid={Boolean(erro) && ondeErro === 'atual'} bind:value={atual} /></label>
      <label class="campo"><span>{primeiro ? 'O seu PIN' : pin ? 'PIN novo' : 'Senha nova'}</span>
        {#if pin}<input class="entrada pin" type={ver ? 'text' : 'password'} inputmode="numeric" autocomplete="off" maxlength="6" required value={novo} oninput={(e) => { novo = e.currentTarget.value.replace(/\D/g, ''); e.currentTarget.value = novo; }} />
        {:else}<input class="entrada" type={ver ? 'text' : 'password'} autocomplete="new-password" maxlength="200" required bind:value={novo} />{/if}
        <small class={['apoio', { ok: !falta }]}>{falta || 'Está bom.'}</small></label>
      {#if pedeAntigo}<label class="campo surge"><span>PIN antigo</span><input class="entrada pin" type={ver ? 'text' : 'password'} inputmode="numeric" autocomplete="off" maxlength="6" value={antigo} oninput={(e) => { antigo = e.currentTarget.value.replace(/\D/g, ''); e.currentTarget.value = antigo; }} /></label>
        <button type="button" class="bt solto" onclick={(e) => prova.pede(origemDe(e), () => { provou = true; antigo = ''; })}>Esqueci o PIN antigo</button>
      {:else if provou && sessao.pode('Prescrever')}<p class="apoio">Se você usa certificado digital, ponha o arquivo de novo na sua conta.</p>{/if}
      <label class="linha ver"><input type="checkbox" bind:checked={ver} />Mostrar o que escrevo</label>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={indo || Boolean(falta) || !atual || (pedeAntigo && !antigo)}>{pin ? 'Guardar o PIN' : 'Trocar a senha'}</button>
    </form>
  {/snippet}
</Pop>

<style>
  .pin {
    letter-spacing: 0.4em;
  }
  .ver {
    min-height: var(--alvo);
  }
  input[type='checkbox'] {
    width: 20px;
    height: 20px;
    accent-color: var(--tinta);
  }
  small.ok {
    color: var(--feito);
  }
</style>
