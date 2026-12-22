/**
 * Em que janela o recado mora. Com um pop-out aberto o navegador trava o resto da página, e só o que está
 * dentro da janela de cima aceita toque. A de cima é a que segura o foco; sem foco, a última que abriu.
 */
export function palco<J extends { open: boolean; contains: (n: N) => boolean }, N>(janelas: Iterable<J>, foco: N): J | null {
  const abertas = [...janelas].filter((j) => j.open);
  return abertas.findLast((j) => j.contains(foco)) ?? abertas.at(-1) ?? null;
}
