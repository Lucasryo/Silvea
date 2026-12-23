import { festa } from './avisos.svelte';
import { instalado, jeitoDe, mesmaVersao } from './aparelho';
import { noAndroid } from './noapp';

/** O navegador avisa que sabe instalar. Ainda não está nos tipos do TypeScript. */
interface Oferta extends Event {
  prompt(): Promise<{ outcome: 'accepted' | 'dismissed' }>;
}
const DISPENSOU = 'silvea:instalar';
const MEIA_HORA = 30 * 60_000;

/** A Silvea instalada no aparelho: quem pode instalar, como, e quando saiu versão nova. */
class Aplicativo {
  #oferta = $state.raw<Oferta | null>(null);
  #dentro = $state(false);
  #dispensou = $state(true);
  /** Saiu versão nova depois que esta tela abriu. Aplicativo fica aberto por dias, e no celular não há botão de recarregar. */
  nova = $state(false);
  readonly jeito = $derived(jeitoDe({ ua: navigator.userAgent, dedos: navigator.maxTouchPoints, oferece: this.#oferta !== null, instalado: this.#dentro }));
  /** No celular vale convidar, uma vez. No computador fica no menu da pessoa. */
  readonly convida = $derived(this.jeito !== null && !this.#dispensou && matchMedia('(pointer: coarse) and (max-width: 900px)').matches);

  /** Antes de desenhar a tela: a oferta do navegador vem cedo e uma vez só. `porta` é a página que abriu esta tela. */
  liga(porta: string): void {
    this.#dentro = noAndroid || instalado();
    try {
      this.#dispensou = localStorage.getItem(DISPENSOU) !== null;
    } catch {
      // Sem lugar para lembrar, o convite voltaria toda vez: melhor não convidar.
    }
    addEventListener('beforeinstallprompt', (e) => {
      e.preventDefault();
      this.#oferta = e as Oferta;
    });
    addEventListener('appinstalled', () => {
      this.#oferta = null;
      this.dispensa();
      festa.mostra('Silvea instalada', 'O ícone já está neste aparelho.');
    });
    if (!import.meta.env.PROD) return;
    navigator.serviceWorker?.register('/sw.js').catch(() => {});
    const peca = document.querySelector<HTMLScriptElement>('script[type=module][src*="/pecas/"]')?.getAttribute('src');
    if (!peca) return;
    let ultima = Date.now();
    const confere = (): void => {
      if (document.hidden || this.nova || Date.now() - ultima < MEIA_HORA) return;
      ultima = Date.now();
      fetch(porta, { cache: 'no-cache', credentials: 'omit' })
        .then(async (r) => void (r.ok && !mesmaVersao(await r.text(), peca) && (this.nova = true)))
        .catch(() => {});
    };
    setInterval(confere, 60_000);
    document.addEventListener('visibilitychange', confere);
  }
  async instala(): Promise<boolean> {
    const o = this.#oferta;
    if (!o) return false;
    const { outcome } = await o.prompt();
    // Cada oferta vale uma vez. Se a pessoa recusou, o navegador manda outra quando achar que deve.
    this.#oferta = null;
    return outcome === 'accepted';
  }
  dispensa(): void {
    this.#dispensou = true;
    try {
      localStorage.setItem(DISPENSOU, '1');
    } catch {
      /* só volta a convidar na próxima abertura */
    }
  }
}
export const app = new Aplicativo();
