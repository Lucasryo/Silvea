/** O que a busca de pessoa sabe quando alguém sai do campo sem escolher. */
export interface Busca { /** O que está escrito. */ texto: string; /** O último nome que a busca respondeu. */ buscou: string; achou: number; pego: boolean; cria: boolean }

/** A lista volta sempre que houve busca e ninguém foi escolhido, também quando a única saída é criar a ficha. */
export const reabre = (b: Busca): boolean => !b.pego && Boolean(b.buscou && b.texto.trim());
/** Nome novo o bastante para virar ficha, e já procurado inteiro: quem escreve "Sofia Prado" não cria "Sofia". */
export const daParaCriar = (b: Pick<Busca, 'texto' | 'buscou' | 'cria'>): boolean => b.cria && b.buscou.length > 2 && b.buscou === b.texto.trim();

export type Saida = { fala: string; botao?: string; faz?: 'cria' | 'abre' };
/** Nome escrito não é pessoa escolhida. A frase só manda tocar no que está na tela, e o passo que falta vem num botão. */
export function aoSair(b: Busca, bicho: boolean): Saida | null {
  if (b.pego || !b.texto.trim()) return null;
  if (!b.buscou || b.buscou !== b.texto.trim()) return { fala: 'Ninguém escolhido ainda. Escreva mais do nome para a lista aparecer.' };
  if (b.achou) return { fala: 'Ninguém escolhido ainda.', botao: 'Ver a lista', faz: 'abre' };
  if (daParaCriar(b)) return { fala: `${b.buscou} ainda não tem ficha.`, botao: 'Criar a ficha', faz: 'cria' };
  return { fala: `Nenhum ${bicho ? 'animal' : 'cadastro'} com esse nome. Confira como está escrito.` };
}
