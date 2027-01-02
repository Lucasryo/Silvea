<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { presa } from '../nucleo/presa.svelte';
  import { prova } from '../nucleo/prova.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { origemDe } from './lugar';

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
  /** Com o certificado em nuvem, a resposta vem de outra empresa: o botão girando calado parece que travou. */
  let demora = $state(false);
  $effect(() => {
    if (!indo) return void (demora = false);
    const t = setTimeout(() => (demora = true), 5000);
    return () => clearTimeout(t);
  });
  let treme = $state(0);
  let campo = $state<HTMLInputElement>();
  let campoSenha = $state<HTMLInputElement>();
  /** Quem nunca criou um PIN cria aqui mesmo, com a senha de entrar, e segue. Só vale para quem está na tela. */
  let cria = $state(untrack(() => rotulo === 'Seu PIN' && sessao.eu?.usuario.tem_pin === false));
  let senha = $state('');
  /** Preso depois de cinco erros. Quem prova de outro jeito que é ela troca o PIN aqui mesmo, e segue: a troca solta na hora. */
  const pausa = presa();
  const meu = $derived(rotulo === 'Seu PIN');
  let troca = $state(false);
  /** O certificado em nuvem pede o celular, ou não respondeu: resolve aqui mesmo, e volta ao PIN. */
  const DA_NUVEM = ['nuvem_autoriza', 'nuvem_fora', 'nuvem_nao_confere', 'certificado_revogado', 'revogacao_nao_conferida'];
  let nuvem = $state(false);
  const vale = $derived((!cria || senha.length > 0) && pronto && /^\d{4,6}$/.test(pin) && !indo && (cria || !pausa.falta));

  // Quando o PIN entra no lugar de outro formulário, o cursor ainda está no campo que saiu, e o foco automático não vem.
  onMount(() => {
    if (foco) void tick().then(() => campo?.focus());
  });

  async function manda(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (!vale) return;
    indo = true;
    erro = '';
    nuvem = false;
    try {
      if (cria) {
        await pede('PUT', '/eu/pin', { senha, pin });
        if (sessao.eu) sessao.eu = { ...sessao.eu, usuario: { ...sessao.eu.usuario, tem_pin: true } };
        cria = troca = false;
        senha = '';
        pausa.solta();
      }
      await onassina(pin);
    } catch (x) {
      if (ehErro(x, 'sem_pin') && meu) cria = true;
      // A senha também prende, e o recado dela já diz quanto falta.
      else if (!cria && pausa.pega(x)) treme++;
      else {
        erro = recado(x);
        nuvem = meu && ehErro(x, ...DA_NUVEM);
        // O PIN estava certo: não treme como se fosse erro de quem digitou.
        if (!nuvem) treme++;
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
    if (erro || cria || pausa.falta) campo?.focus();
  }
</script>

<form onsubmit={manda} class="pilha">
  {#if cria}<p class="novo surge"><b>{troca ? 'Um PIN novo solta na hora.' : 'Você ainda não tem PIN.'}</b> Escolha um agora, de 4 a 6 números. É ele que confirma daqui para a frente.{troca && sessao.pode('Prescrever') ? ' Se você usa certificado digital, ponha o arquivo de novo na sua conta.' : ''}</p>{/if}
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
  <p class="erro" role="alert">{pausa.falta && !cria ? `Muitas tentativas. Espere ${pausa.diz}${meu ? ', ou confirme de outro jeito que é você' : ''}.` : erro}</p>
  <button class="bt tinta todo" disabled={!vale}>
    {#if indo}<span class="girando"></span>{/if}{cria ? `${troca ? 'Trocar' : 'Criar'} o PIN${acao.includes(' e ') ? ',' : ' e'} ${acao.charAt(0).toLowerCase()}${acao.slice(1)}` : acao}
  </button>
  {#if demora}<p class="miudo surge" role="status">Ainda não terminou. Pode levar até um minuto. Deixe esta tela aberta.</p>{/if}
  {#if pausa.falta && meu && !cria}<button type="button" class="bt solto" onclick={(e) => prova.pede(origemDe(e), () => { cria = troca = true; erro = pin = ''; void tick().then(() => campo?.focus()); })}>Confirmar de outro jeito</button>{/if}
</form>
{#if nuvem}{#await import('../certificado/Nuvem.svelte') then { default: Nuvem }}<div class="nuvem surge"><Nuvem noPin onpronto={() => { nuvem = false; erro = ''; void tick().then(() => campo?.focus()); }} /></div>{/await}{/if}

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
  .nuvem {
    margin-top: 14px;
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
    background: var(--papel);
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
