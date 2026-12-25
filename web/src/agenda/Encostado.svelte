<script lang="ts">
  import { onMount } from 'svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';

  /**
   * O cartão que encosta no pé da tela sem tirar ninguém do que está fazendo. Depois de um tempo ele não some:
   * vira gota e voa para o botão que guarda o assunto (`para`), onde continua à vista.
   */
  interface Props { titulo: string; sub: string; botao: string; tempo: number; para?: string; dispensa: string; onabre: (de: Origem) => void; onsai: () => void }
  const { titulo, sub, botao, tempo, para, dispensa, onabre, onsai }: Props = $props();
  let carta: HTMLElement;
  let t: ReturnType<typeof setTimeout>;
  const conta = (): void => {
    clearTimeout(t);
    t = setTimeout(() => void sai(), tempo);
  };
  onMount(() => {
    conta();
    return () => clearTimeout(t);
  });
  async function sai(): Promise<void> {
    clearTimeout(t);
    const alvo = para ? [...document.querySelectorAll<HTMLElement>(para)].find((x) => x.offsetWidth) : undefined;
    if (!matchMedia('(prefers-reduced-motion: reduce)').matches) {
      const a = carta.getBoundingClientRect();
      const b = alvo?.getBoundingClientRect();
      const fim = b ? { transform: `translate(${b.x + b.width / 2 - a.x - a.width / 2}px, ${b.y + b.height / 2 - a.y - a.height / 2}px) scale(.06)`, borderRadius: '50%', opacity: 0.2 } : { transform: 'translateY(16px)', opacity: 0 };
      await carta.animate([{}, fim], { duration: b ? 420 : 160, easing: 'cubic-bezier(.22,1,.36,1)', fill: 'forwards' }).finished.catch(() => {});
    }
    onsai();
  }
</script>

<aside bind:this={carta} class="sem-papel" role="status" onpointerenter={() => clearTimeout(t)} onpointerleave={conta} onfocusin={() => clearTimeout(t)} onfocusout={conta}>
  <span class="gota" aria-hidden="true"></span>
  <div class="cresce"><b>{titulo}</b><small>{sub}</small></div>
  <button class="bt" onclick={(e) => { clearTimeout(t); onabre(origemDe(e)); }}>{botao}</button>
  <button class="bt solto so" aria-label={dispensa} title={dispensa} onclick={() => void sai()}><Icone nome="x" /></button>
</aside>

<style>
  aside {
    display: flex;
    align-items: center;
    gap: 12px;
    width: min(420px, calc(100vw - 24px));
    padding: 12px 10px 12px 16px;
    border: 1px solid var(--linha);
    border-radius: 14px;
    background: var(--papel);
    box-shadow: var(--sombra-alta, 0 14px 40px rgb(20 20 22 / 16%));
    pointer-events: auto;
    animation: vem 480ms var(--curva);
  }
  @keyframes vem {
    from {
      opacity: 0;
      transform: translateY(24px) scale(0.94);
    }
  }
  .gota {
    flex: none;
    width: 14px;
    height: 14px;
    rotate: 45deg;
    border-radius: 50% 0 50% 50%;
    background: var(--ambar);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
</style>
