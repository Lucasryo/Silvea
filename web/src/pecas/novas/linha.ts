/** A linha inteira abre o detalhe no mouse, menos onde já há um botão, um link ou texto sendo escolhido. */
export const naLinha = (f: (e: MouseEvent) => void) => (e: MouseEvent): void => {
  if ((e.target as Element).closest('button, a, input, label') || String(getSelection())) return;
  f(e);
};
