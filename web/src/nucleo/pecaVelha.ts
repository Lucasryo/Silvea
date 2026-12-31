const CHAVE = 'silvea.recarregou';
const UM_MINUTO = 60_000;
/** Por que a tela não se atualizou sozinha: há texto que se perderia, ou o servidor não respondeu. */
export type Porque = 'versao' | 'rede';

/**
 * Depois de publicar uma versão nova, a peça antiga some do servidor: recarrega, e uma vez só por minuto. Sem internet a
 * peça também não vem, e aí recarregar derrubaria a tela com a consulta aberta: só recarrega se o servidor responder.
 * Quando não recarrega, avisa: calada, a janela que não abriu parece botão quebrado.
 */
export async function recarrega(agora: number, porta: string, vai: () => void, avisa: (porque: Porque) => void = () => {}, emUso: () => boolean = () => false): Promise<boolean> {
  const r = navigator.onLine ? await fetch(porta, { cache: 'no-store', credentials: 'omit' }).catch(() => null) : null;
  if (!r?.ok) {
    avisa('rede');
    return false;
  }
  if (haPouco(agora) || emUso()) {
    avisa('versao');
    return false;
  }
  sessionStorage.setItem(CHAVE, String(agora));
  vai();
  return true;
}
const haPouco = (agora: number): boolean => agora - Number(sessionStorage.getItem(CHAVE) ?? 0) < UM_MINUTO;

/** Cada navegador diz do seu jeito que a peça não veio. */
const DE_PECA = /dynamically imported module|importing a module script failed|unable to preload css/i;
/** Peça que falta logo depois de publicar é esperada, e a página se atualiza. Se falta de novo em seguida, é defeito. */
export const pecaEsperada = (e: unknown, agora: number): boolean => e instanceof Error && DE_PECA.test(e.message) && !haPouco(agora);

type Campo = HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement;
let tocados: Element[] = [];
const texto = (e: Element): string => ((e as HTMLElement).isContentEditable ? (e.textContent ?? '') : ((e as Campo).value ?? '')).trim();
/** Busca e senha se escrevem de novo sem dor. O resto é trabalho de alguém. */
const DE_PASSAGEM = 'input[type="search"], input[type="password"], [role="combobox"], [autocomplete="username"], [autocomplete="one-time-code"]';
function anota(e: Event): void {
  const x = e.target;
  if (!(x instanceof Element) || x.matches(DE_PASSAGEM)) return;
  tocados = tocados.filter((t) => t.isConnected && t !== x);
  tocados.push(x);
}
/** Recarregar agora levaria algo embora: texto na tela, ligação de vídeo, ou o que a própria tela diz que falta guardar. */
export function temTrabalho(): boolean {
  if (tocados.some((t) => t.isConnected && texto(t))) return true;
  if ([...document.querySelectorAll<HTMLMediaElement>('video, audio')].some((v) => v.srcObject)) return true;
  return !dispatchEvent(new Event('beforeunload', { cancelable: true }));
}

/** Uma vez, na porta de cada página. `avisa` diz à pessoa quando a tela não pôde se atualizar sozinha. */
export function cuidaDasPecas(porta: string, avisa: (porque: Porque, atualiza: () => void) => void = () => {}): void {
  addEventListener('input', anota, true);
  let olhando = false;
  const vai = (): void => location.reload();
  const olha = (agora: number): Promise<unknown> => recarrega(agora, porta, vai, (q) => avisa(q, q === 'rede' ? () => void volta() : vai), temTrabalho);
  /** O botão de quem estava sem internet: só recarrega se ela voltou, senão a tela aberta se perderia. */
  const volta = async (): Promise<void> => {
    const r = await fetch(porta, { cache: 'no-store', credentials: 'omit' }).catch(() => null);
    if (r?.ok) vai();
    else avisa('rede', () => void volta());
  };
  addEventListener('vite:preloadError', () => {
    // Uma tela pede várias peças de uma vez, e todas faltam juntas.
    if (olhando) return;
    olhando = true;
    void olha(Date.now()).finally(() => (olhando = false));
  });
}
