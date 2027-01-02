/**
 * O que cabe na barra de cima, numa linha só. A semana e o dia têm a mesma altura: trocar de um para o outro não pode descer a grade.
 * Quando aperta, os nomes viram uma lista e o Quem ligou fica em Mais, onde ele também mora.
 */
export interface NaBarra { nomes: boolean; linha: boolean }
/** Segmento de ver, setas com a data mais comprida, Hoje, Mais, Espera, Marcar e os vãos. */
const FIXO = { dia: 765, semana: 755 };
const COLUNAS = 160;
const LISTA = 160;
const LINHA = 110;
const dosNomes = (n: string[]): number => n.reduce((a, x) => a + x.length * 7.2 + 28, 4);
export function naBarra(largura: number, modo: 'dia' | 'semana', nomes: string[]): NaBarra {
  // Antes de medir, a tela larga: é a que não esconde nada.
  if (!largura) return { nomes: true, linha: true };
  const sobra = largura - FIXO[modo];
  if (modo === 'dia') return { nomes: true, linha: sobra >= COLUNAS + LINHA };
  const cabem = nomes.length < 2 ? 0 : dosNomes(nomes);
  if (sobra >= cabem + LINHA) return { nomes: true, linha: true };
  return { nomes: false, linha: sobra >= LISTA + LINHA };
}
