<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { parado } from '../nucleo/parado.svelte';
  import { presa } from '../nucleo/presa.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaLongo, hora } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { Eu } from '../nucleo/tipos';
  import type { Falta } from '../acesso/tipos';
  import Cobre from './Cobre.svelte';
  import Logo from './Logo.svelte';
  import Rosto from './Rosto.svelte';

  /**
   * A tela travada. Cobre tudo sem desmontar nada: o que estava aberto e escrito continua embaixo, fora da vista,
   * do leitor de tela e da impressão. Volta com o PIN de quem estava, ou com a senha de quem não tem PIN.
   * Cobre também quando o acesso vence com algo escrito: aí só a senha abre.
   */
  const { aberta }: { /** Há algo embaixo para voltar, ou a página abriu já travada. */ aberta: boolean } = $props();
  const eu = $derived(sessao.eu!.usuario);
  const nome = $derived(primeiro(eu.nome));
  let campo = $state<HTMLInputElement>();
  /** Quem abriu a clínica pelo site ainda não criou o PIN: pedir um seria pedir o que não existe. */
  const temPin = $derived(eu.tem_pin !== false);
  let quer = $state<'pin' | 'senha'>(untrack(() => (temPin ? 'pin' : 'senha')));
  const por = $derived(sessao.venceu ? 'senha' : quer);
  let falta = $state.raw<Falta | null>(null);
  let v = $state('');
  let erro = $state('');
  /** O PIN e a senha prendem cada um por si: com um preso, o outro ainda abre. */
  const presas = { pin: presa(), senha: presa() };
  const espera = $derived(presas[por].falta);
  let indo = $state(false);
  let troca = $state(false);
  let treme = $state(0);
  async function muda(x: 'pin' | 'senha', diz = ''): Promise<void> {
    quer = x;
    v = '';
    erro = diz;
    await tick();
    campo?.focus();
  }
  async function volta(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (indo || espera || !v) return;
    indo = true;
    erro = '';
    try {
      if (sessao.venceu) {
        falta = await sessao.entraDeNovo(v);
        if (!falta) return;
        v = '';
        indo = false;
        return;
      }
      await pede('POST', '/eu/conferir', { [por]: v });
      // Outra pessoa entrou por outra aba: o PIN é dela, e o que está aqui embaixo não.
      if ((await le<Eu>('/eu')).usuario.id !== eu.id) return location.reload();
      return parado.solta();
    } catch (x) {
      if (ehErro(x, 'sem_pin')) {
        indo = false;
        return void muda('senha', 'Você ainda não criou o PIN. Entre com a senha.');
      }
      if (!presas[por].pega(x)) erro = recado(x);
      treme++;
    }
    v = '';
    indo = false;
    await tick();
    campo?.focus();
  }
  async function sai(): Promise<void> {
    indo = true;
    // Continua coberta até a página trocar. O que ainda está subindo sobe antes.
    await sessao.sai(true);
  }
</script>

<Cobre rotulo={sessao.venceu ? 'Entre de novo' : 'Tela travada'}>
  <header><Logo t={22} /><span class="corta">{sessao.clinica?.nome ?? ''}</span></header>
  <div class="meio">
    <p class="hora" aria-hidden="true">{hora(sessao.minuto)}</p>
    <p class="dia">{alta(diaLongo(sessao.hoje))}</p>
    <div class="quem"><Rosto nome={eu.nome} t={44} /><span><b>{eu.nome}</b><small>{sessao.venceu ? 'O seu acesso venceu. O que você escreveu continua aqui.' : aberta ? 'O que estava aberto continua como ficou.' : 'A tela travou por falta de uso.'}</small></span></div>
    {#if troca}
      <div class="pilha surge">
        <p>{aberta ? `O que ${nome} escreveu e não guardou se perde. O que já foi guardado continua.` : 'A outra pessoa entra com o próprio e-mail e a própria senha.'}</p>
        <div class="linha"><button class="bt cresce" disabled={indo} onclick={() => { troca = false; void muda(por); }}>Voltar</button><button class="bt tinta cresce" disabled={indo} onclick={sai}>Sair e trocar</button></div>
      </div>
    {:else if falta}
      {#await import('../acesso/Fator.svelte') then { default: Fator }}
        <Fator veio={falta} base="/entrar" de="{sessao.clinica?.nome ?? 'Silvea'}, {eu.email}" onpassou={() => sessao.voltou()} onvolta={(r) => { falta = null; void muda('senha', r); }} />
      {/await}
    {:else}
      <form class="pilha" onsubmit={volta}>
        <label class="campo"><span>{por === 'pin' ? `PIN de ${nome}` : `Senha de ${nome}`}</span>
          {#key treme}<span class={{ treme: treme > 0 }}>{#if por === 'pin'}<input bind:this={campo} class="entrada pin" type="password" inputmode="numeric" autocomplete="off" maxlength="6" value={v} oninput={(e) => (v = e.currentTarget.value = e.currentTarget.value.replace(/\D/g, ''))} aria-invalid={erro ? 'true' : undefined} />
          {:else}<input bind:this={campo} class="entrada" type="password" autocomplete="current-password" bind:value={v} aria-invalid={erro ? 'true' : undefined} />{/if}</span>{/key}</label>
        <p class="erro" role="alert">{espera ? `Muitas tentativas. Espere ${presas[por].diz}${sessao.venceu || !temPin || presas[por === 'pin' ? 'senha' : 'pin'].falta ? '' : por === 'pin' ? ', ou use a sua senha' : ', ou use o PIN'}.` : erro}</p>
        <button class="bt tinta todo" disabled={indo || espera > 0 || (por === 'pin' ? v.length < 4 : !v)}>{#if indo}<span class="girando"></span>{/if}{sessao.venceu ? 'Entrar de novo' : 'Voltar'}</button>
        <div class="linha larga">{#if !sessao.venceu && temPin}<button type="button" class="bt solto" onclick={() => muda(por === 'pin' ? 'senha' : 'pin')}>{por === 'pin' ? 'Usar a senha' : 'Usar o PIN'}</button>{/if}<button type="button" class="bt solto" onclick={() => (troca = true)}>Não é {nome}?</button></div>
      </form>
    {/if}
  </div>
</Cobre>

<style>
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
    padding: 18px 24px;
    color: var(--tinta-2);
  }
  .meio {
    align-self: center;
    justify-self: center;
    width: min(340px, calc(100vw - 40px));
    padding-bottom: 12vh;
  }
  .hora {
    font-size: 64px;
    font-weight: 600;
    letter-spacing: -0.045em;
    line-height: 1;
  }
  .dia {
    margin: 8px 0 34px;
    color: var(--tinta-2);
  }
  .quem {
    display: flex;
    align-items: center;
    gap: 13px;
    margin-bottom: 20px;
  }
  b,
  small {
    display: block;
  }
  b {
    font-size: 16px;
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .pin {
    font-size: 20px;
    letter-spacing: 0.4em;
  }
  .erro:empty {
    display: none;
  }
  .treme {
    display: block;
    animation: treme 360ms;
  }
  @keyframes treme {
    25% {
      transform: translateX(-7px);
    }
    60% {
      transform: translateX(5px);
    }
  }
</style>
