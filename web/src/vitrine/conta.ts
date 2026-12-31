/** A conta do horário vazio, com os números de quem lê. O HTML já traz o exemplo somado. */
export function ligaConta(conta: HTMLElement): void {
  const [vezes, valor] = [...conta.querySelectorAll('input')] as [HTMLInputElement, HTMLInputElement];
  const soma = (): void => {
    const n = Math.round((Math.max(0, Number(vezes.value)) * Math.max(0, Number(valor.value)) * 52) / 12);
    conta.querySelector('output')!.textContent = `são R$ ${n.toLocaleString('pt-BR')} por mês`;
    for (const x of [vezes, valor]) x.style.width = `${Math.max(1, x.value.length) + 0.1}ch`;
  };
  conta.addEventListener('input', soma);
  soma();
}
