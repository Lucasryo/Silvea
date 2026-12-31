import { temTrabalho } from '../nucleo/pecaVelha';

const passoDaqui = (): number | undefined => (history.state as { passo?: number } | null)?.passo;
/**
 * Voltar do navegador com uma janela escrita não troca a tela por baixo dela: desfaz o passo e a janela se fecha como em
 * Esc, que pergunta antes. Cada lugar visitado guarda o seu número; o que chega sem número é toque num link, e segue.
 * Devolve quem diz se a mudança de endereço vale.
 */
export function ouveVoltar(): () => boolean {
  let passo = passoDaqui() ?? 0;
  let janela: Element | undefined;
  history.replaceState({ passo }, '');
  return () => {
    const p = passoDaqui();
    if (p === undefined) history.replaceState({ passo: ++passo }, '');
    else if (janela) {
      janela.dispatchEvent(new Event('cancel', { cancelable: true }));
      janela = undefined;
      return false;
    } else if (p !== passo) {
      janela = temTrabalho() ? [...document.querySelectorAll('dialog[open]')].at(-1) : undefined;
      if (janela) {
        history.go(passo - p);
        return false;
      }
      passo = p;
    }
    return true;
  };
}
