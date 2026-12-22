<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { ehErro, ErroApi, le, pede, recado } from '../nucleo/api';
  import { parado } from '../nucleo/parado.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaLongo, hora } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { Eu } from '../nucleo/tipos';
  import Icone from './Icone.svelte';
  import Logo from './Logo.svelte';
  import Rosto from './Rosto.svelte';

  /**
   * A tela travada. Cobre tudo sem desmontar nada: o que estava aberto e escrito continua embaixo, fora da vista,
   * do leitor de tela e da impressão. Volta com o PIN de quem estava, ou com a senha de quem não tem PIN.
   */
  const { aberta }: { /** Há algo embaixo para voltar, ou a página abriu já travada. */ aberta: boolean } = $props();
  const eu = $derived(sessao.eu!.usuario);
  const nome = $derived(primeiro(eu.nome));
  let janela: HTMLDialogElement;
  let campo = $state<HTMLInputElement>();
  let por = $state<'pin' | 'senha'>('pin');
  let v = $state('');
  let erro = $state('');
  let espera = $state(0);
  let indo = $state(false);
  let troca = $state(false);
  let treme = $state(0);
  $effect(() => {
    if (!espera) return;
    const t = setTimeout(() => espera--, 1000);
    return () => clearTimeout(t);
  });
  onMount(() => {
    const antes = document.activeElement as HTMLElement | null;
    document.documentElement.classList.add('travada');
    janela.showModal();
    campo?.focus();
    // Atalho de tela não corre embaixo da trava, e janela que abrir depois não passa por cima dela.
    const tecla = (e: KeyboardEvent): void => {
      if (e.key === 'Escape') e.preventDefault();
      if (!janela.contains(e.target as Node)) {
        e.stopImmediatePropagation();
        if (e.key !== 'Tab') e.preventDefault();
      }
    };
    const olho = new MutationObserver((l) => {
      if (!l.some((m) => m.target !== janela && (m.target as HTMLDialogElement).open)) return;
      const f = document.activeElement as HTMLElement | null;
      janela.close();
      janela.showModal();
      if (f && janela.contains(f)) f.focus();
      else campo?.focus();
    });
    addEventListener('keydown', tecla, true);
    olho.observe(document.body, { subtree: true, attributes: true, attributeFilter: ['open'] });
    return () => {
      removeEventListener('keydown', tecla, true);
      olho.disconnect();
      document.documentElement.classList.remove('travada');
      janela.close();
      if (antes?.isConnected) antes.focus({ preventScroll: true });
    };
  });
  async function muda(x: 'pin' | 'senha', diz = ''): Promise<void> {
    por = x;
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
      await pede('POST', '/eu/conferir', { [por]: v });
      // Outra pessoa entrou por outra aba: o PIN é dela, e o que está aqui embaixo não.
      if ((await le<Eu>('/eu')).usuario.id !== eu.id) return location.reload();
      return parado.solta();
    } catch (x) {
      if (ehErro(x, 'sem_pin')) {
        indo = false;
        return void muda('senha', 'Você ainda não criou o PIN. Entre com a senha.');
      }
      if (x instanceof ErroApi && x.codigo === 'muitas_tentativas') espera = Math.max(5, x.segundos);
      else erro = recado(x);
      treme++;
    }
    v = '';
    indo = false;
    await tick();
    campo?.focus();
  }
  async function sai(): Promise<void> {
    indo = true;
    // O que ainda está subindo sobe antes: as telas já guardam ao fechar a página.
    dispatchEvent(new Event('pagehide'));
    await new Promise((ok) => setTimeout(ok, 700));
    parado.entrou();
    await sessao.sai();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<dialog bind:this={janela} class="trava" aria-label="Tela travada" oncancel={(e) => e.preventDefault()}>
  <header><Logo t={22} /><span class="corta">{sessao.clinica?.nome ?? ''}</span></header>
  <div class="meio">
    <p class="hora" aria-hidden="true">{hora(sessao.minuto)}</p>
    <p class="dia">{alta(diaLongo(sessao.hoje))}</p>
    <div class="quem"><Rosto nome={eu.nome} t={44} /><span><b>{eu.nome}</b><small>{aberta ? 'O que estava aberto continua como ficou.' : 'A tela travou por falta de uso.'}</small></span></div>
    {#if troca}
      <div class="pilha surge">
        <p>{aberta ? `O que ${nome} escreveu e não guardou se perde. O que já foi guardado continua.` : 'A outra pessoa entra com o próprio e-mail e a própria senha.'}</p>
        <div class="linha"><button class="bt cresce" disabled={indo} onclick={() => { troca = false; void muda(por); }}>Voltar</button><button class="bt tinta cresce" disabled={indo} onclick={sai}>Sair e trocar</button></div>
      </div>
    {:else}
      <form class="pilha" onsubmit={volta}>
        <label class="campo"><span>{por === 'pin' ? `PIN de ${nome}` : `Senha de ${nome}`}</span>
          {#key treme}<span class={{ treme: treme > 0 }}>{#if por === 'pin'}<input bind:this={campo} class="entrada pin" type="password" inputmode="numeric" autocomplete="off" maxlength="6" value={v} oninput={(e) => (v = e.currentTarget.value = e.currentTarget.value.replace(/\D/g, ''))} aria-invalid={erro ? 'true' : undefined} />
          {:else}<input bind:this={campo} class="entrada" type="password" autocomplete="current-password" bind:value={v} aria-invalid={erro ? 'true' : undefined} />{/if}</span>{/key}</label>
        <p class="erro" role="alert">{espera ? `Muitas tentativas. Volte em ${espera} segundos.` : erro}</p>
        <button class="bt tinta todo" disabled={indo || espera > 0 || (por === 'pin' ? v.length < 4 : !v)}>{#if indo}<span class="girando"><Icone nome="historia" t={16} /></span>{/if}Voltar</button>
        <div class="linha larga"><button type="button" class="bt solto" onclick={() => muda(por === 'pin' ? 'senha' : 'pin')}>{por === 'pin' ? 'Usar a senha' : 'Usar o PIN'}</button><button type="button" class="bt solto" onclick={() => (troca = true)}>Não é {nome}?</button></div>
      </form>
    {/if}
  </div>
</dialog>

<style>
  /* Visibilidade, e não sumiço: cada tela guarda a rolagem, o texto e a seleção como estavam. */
  :global(html.travada body *:not(.trava, .trava *)) {
    visibility: hidden !important;
  }
  .trava {
    display: grid;
    grid-template-rows: auto 1fr;
    width: 100vw;
    max-width: none;
    height: 100dvh;
    max-height: none;
    margin: 0;
    padding: 0;
    border: 0;
    background: #fff;
    color: var(--tinta);
  }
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
