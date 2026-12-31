type Campo = HTMLInputElement | HTMLTextAreaElement;
/** Só texto de formulário: escolha se refaz num toque, busca e PIN não são trabalho, e o que salva sozinho mora fora de `form`. */
const DE_TEXTO = 'form :is(textarea, input:not([type=checkbox], [type=radio], [type=search], [type=password], [type=file], [type=range], [type=color], [role=combobox], [autocomplete=one-time-code]))';
/**
 * Alguém escreveu nesta janela, e o texto ainda está lá? Um toque fora dela não pode levar embora uma ficha inteira.
 * Vale o que mudou desde que a pessoa entrou no campo: o que já veio preenchido não conta.
 */
export function ouveEscrita(janela: HTMLElement): () => boolean {
  const antes = new Map<Campo, string>();
  // Na captura: a tela pode arrumar o valor assim que ele chega.
  const guarda = (e: Event): void => {
    const x = e.target;
    if (x instanceof HTMLElement && x.matches(DE_TEXTO) && !antes.has(x as Campo)) antes.set(x as Campo, (x as Campo).value);
  };
  for (const n of ['focusin', 'beforeinput']) janela.addEventListener(n, guarda, true);
  return () => [...antes].some(([x, v]) => x.isConnected && x.value.trim() !== v.trim() && x.value.trim() !== '');
}
