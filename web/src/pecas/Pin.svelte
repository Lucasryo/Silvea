<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import Icone from './Icone.svelte';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';

  /** PIN de quem assina. Um campo só, para teclado, colar e leitor de tela funcionarem sem truque. */
  interface Props {
    acao: string;
    /** De quem é o PIN, quando não é de quem está na tela. */
    rotulo?: string;
    pronto?: boolean;
    foco?: boolean;
    /** Recebe o PIN. Se falhar, o recado do servidor aparece aqui e o campo limpa. */
    onassina: (pin: string) => Promise<void>;
  }
  const { acao, rotulo = 'Seu PIN', pronto = true, foco = false, onassina }: Props = $props();
  let pin = $state('');
  let indo = $state(false);
  let erro = $state('');
  let treme = $state(0);
  let campo = $state<HTMLInputElement>();
  let campoSenha = $state<HTMLInputElement>();
  /** Quem nunca criou um PIN cria aqui mesmo, com a senha de entrar, e segue. Só vale para quem está na tela. */
  let cria = $state(untrack(() => rotulo === 'Seu PIN' && sessao.eu?.usuario.tem_pin === false));
  let senha = $state('');
  const vale = $derived((!cria || senha.length > 0) && pronto && /^\d{4,6}$/.test(pin) && !indo);

  // Quando o PIN entra no lugar de outro formulário, o cursor ainda está no campo que saiu, e o foco automático não vem.
  onMount(() => {
    if (foco) void tick().then(() => campo?.focus());
  });

  async function manda(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (!vale) return;
    indo = true;
    erro = '';
    try {
      if (cria) {
        await pede('PUT', '/eu/pin', { senha, pin });
        if (sessao.eu) sessao.eu = { ...sessao.eu, usuario: { ...sessao.eu.usuario, tem_pin: true } };
        cria = false;
        senha = '';
      }
      await onassina(pin);
    } catch (x) {
      if (ehErro(x, 'sem_pin') && rotulo === 'Seu PIN') cria = true;
      else {
        erro = recado(x);
        treme++;
      }
      // Senha errada ao criar: o PIN escolhido fica, e só a senha se escreve de novo.
      if (cria && ehErro(x, 'senha_errada')) {
        senha = '';
        indo = false;
        await tick();
        return campoSenha?.focus();
      }
    }
    pin = '';
    indo = false;
    // O campo renasce para tremer: o foco vai para o novo.
    await tick();
    if (erro || cria) campo?.focus();
  }
</script>

<form onsubmit={manda} class="pilha">
  {#if cria}<p class="novo surge"><b>Você ainda não tem PIN.</b> Escolha um agora, de 4 a 6 números. É ele que confirma daqui para a frente.</p>{/if}
  <label class="campo">
    <span>{cria ? 'PIN novo' : rotulo}</span>
    {#key treme}
      <span class={['casas', { treme: treme > 0, apagado: !pronto }]}>
        <input
          bind:this={campo}
          bind:value={pin}
          type="password"
          inputmode="numeric"
          autocomplete="off"
          maxlength="6"
          pattern="[0-9]*"
          disabled={!pronto || indo}
          data-foco={foco || undefined}
          aria-invalid={erro ? 'true' : undefined}
          oninput={() => (pin = pin.replace(/\D/g, ''))}
        />
        {#each Array.from({ length: Math.max(4, pin.length) }, (_, i) => i) as i (i)}<i class={{ cheia: i < pin.length, vez: i === pin.length }}></i>{/each}
      </span>
    {/key}
  </label>
  {#if cria}<label class="campo surge"><span>A senha com que você entra</span><input bind:this={campoSenha} class="entrada" type="password" autocomplete="current-password" bind:value={senha} disabled={indo} /></label>{/if}
  <p class="erro" role="alert">{erro}</p>
  <button class="bt tinta todo" disabled={!vale}>
    {#if indo}<span class="girando"><Icone nome="historia" t={18} /></span>{/if}{cria ? `Criar o PIN e ${acao.charAt(0).toLowerCase()}${acao.slice(1)}` : acao}
  </button>
</form>

<style>
  .novo {
    padding: 11px 13px;
    border-radius: var(--r);
    background: var(--suave);
    font-size: 13.5px;
  }
  .novo b {
    font-weight: 600;
  }
  .casas {
    position: relative;
    display: flex;
    gap: 10px;
    min-height: 46px;
  }
  .casas input {
    position: absolute;
    inset: 0;
    width: 100%;
    opacity: 0;
    font-size: 14px;
    z-index: 1;
  }
  i {
    flex: 1;
    display: grid;
    place-items: center;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: var(--nevoa);
  }
  i::after {
    content: '';
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--tinta);
    transform: scale(0);
    transition: transform 180ms var(--curva);
  }
  i.cheia::after {
    transform: scale(1);
  }
  input:focus ~ i.vez,
  input:focus ~ i:last-of-type.cheia {
    border-color: var(--cor);
    box-shadow: 0 0 0 1px var(--cor);
    background: #fff;
  }
  .apagado {
    opacity: 0.45;
  }
  .erro {
    min-height: 20px;
  }
  .erro:empty {
    display: none;
  }
  .treme {
    animation: treme 320ms var(--curva);
  }
  @keyframes treme {
    25% {
      transform: translateX(-7px);
    }
    65% {
      transform: translateX(5px);
    }
  }
</style>
