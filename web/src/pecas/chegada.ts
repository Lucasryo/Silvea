/** Campo que chega depois da janela aberta: recebe o foco que a janela não achou a quem dar, sem tirar de quem já escreve. */
export function aoChegar(campo: HTMLElement): void {
  const onde = document.activeElement;
  if (!onde || onde === document.body || onde.matches('.carta-pop')) campo.focus({ preventScroll: true });
}
