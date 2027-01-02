/**
 * Um grupo de botões é uma parada só do Tab, como um grupo de opções: as setas andam dentro, Enter ou espaço escolhe.
 * Quem marca pelo teclado atravessa a janela sem passar por cada hora livre. Entra no escolhido, ou no primeiro.
 */
export function umTab(caixa: HTMLElement): () => void {
  const botoes = (): HTMLButtonElement[] => [...caixa.querySelectorAll<HTMLButtonElement>('button:not([disabled])')];
  const acerta = (): void => {
    const l = botoes();
    const porta = l.find((b) => b === document.activeElement) ?? l.find((b) => b.getAttribute('aria-pressed') === 'true') ?? l[0];
    for (const b of l) b.tabIndex = b === porta ? 0 : -1;
  };
  const anda = (e: KeyboardEvent): void => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const l = botoes(), i = l.indexOf(document.activeElement as HTMLButtonElement);
    const para = { ArrowRight: i + 1, ArrowDown: i + 1, ArrowLeft: i - 1, ArrowUp: i - 1, Home: 0, End: l.length - 1 }[e.key];
    if (i < 0 || para === undefined) return;
    e.preventDefault();
    l[(para + l.length) % l.length]!.focus();
  };
  const olho = new MutationObserver(acerta);
  olho.observe(caixa, { childList: true, subtree: true, attributeFilter: ['aria-pressed', 'disabled'] });
  caixa.addEventListener('keydown', anda);
  caixa.addEventListener('focusin', acerta);
  caixa.addEventListener('focusout', acerta);
  acerta();
  return () => {
    olho.disconnect();
    caixa.removeEventListener('keydown', anda);
    caixa.removeEventListener('focusin', acerta);
    caixa.removeEventListener('focusout', acerta);
  };
}
