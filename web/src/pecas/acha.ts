import { cpfCerto } from '../recibos/regra';

/** O que a busca de pessoa sabe quando alguém sai do campo sem escolher. */
export interface Busca { /** O que está escrito. */ texto: string; /** O último nome que a busca respondeu. */ buscou: string; achou: number; pego: boolean; cria: boolean }

/** Só número, com o que se usa para separar: quem liga é procurado pelo telefone, e às vezes pelo CPF. */
export const ehNumero = (t: string): boolean => /^\s*\+?[\d\s().-]+$/.test(t);
/** Data de nascimento: acha quem nasceu no dia, mas não é nome nem telefone de ficha nova. */
export const ehData = (t: string): boolean => /^\s*\d{1,2}[/.-]\d{1,2}[/.-](?:\d{2}|\d{4})\s*$/.test(t);
const digitos = (t: string): number => t.replace(/\D/g, '').length;
/** O que foi escrito na busca vai para o campo certo da ficha nova. Celular começa com 9 depois do DDD: na dúvida com o CPF, é celular. */
export function separa(t: string): { nome: string; telefone: string; cpf: string } {
  // "Seu Bruno" é jeito de chamar: na ficha entra o nome.
  const v = t.trim().replace(/^(?:seu|dona|sra?\.?|d\.)\s+(?=\p{L})/iu, ''), n = v.replace(/\D/g, '');
  if (ehData(v)) return { nome: '', telefone: '', cpf: '' };
  // "Evaldo Guimarães, 11 98888-7777": o nome fica no nome, e o telefone vai para o campo dele.
  const junto = /^(.*?\p{L})[\s,]+(\(?\d{2}\)?\s?9?\d{4}[-\s]?\d{4}|9?\d{4}[-\s]?\d{4})$/u.exec(v);
  if (junto) return { nome: junto[1]!, telefone: junto[2]!, cpf: '' };
  if (!ehNumero(v)) return { nome: v, telefone: '', cpf: '' };
  const cpf = cpfCerto(v) && !v.includes('(') && (v.includes('.') || n[2] !== '9');
  return { nome: '', telefone: cpf ? '' : v, cpf: cpf ? v : '' };
}

/** A lista volta sempre que houve busca e ninguém foi escolhido, também quando a única saída é criar a ficha. */
export const reabre = (b: Busca): boolean => !b.pego && Boolean(b.buscou && b.texto.trim());
/** Nome novo o bastante para virar ficha, e já procurado inteiro: quem escreve "Sofia Prado" não cria "Sofia". Número pela metade também não. */
export const daParaCriar = (b: Pick<Busca, 'texto' | 'buscou' | 'cria'>): boolean => b.cria && !ehData(b.buscou) && b.buscou.length > 2 && b.buscou === b.texto.trim() && (!ehNumero(b.buscou) || digitos(b.buscou) > 7);

export type Saida = { fala: string; botao?: string; faz?: 'cria' | 'abre' };
/** Nome escrito não é pessoa escolhida. A frase só manda tocar no que está na tela, e o passo que falta vem num botão. */
export function aoSair(b: Busca, bicho: boolean): Saida | null {
  if (b.pego || !b.texto.trim()) return null;
  if (!b.buscou || b.buscou !== b.texto.trim()) return { fala: 'Ninguém escolhido ainda. Escreva mais do nome para a lista aparecer.' };
  if (b.achou) return { fala: 'Ninguém escolhido ainda.', botao: 'Ver a lista', faz: 'abre' };
  if (daParaCriar(b)) return { fala: ehNumero(b.buscou) ? 'Ninguém com esse número ainda.' : `${b.buscou} ainda não tem ficha.`, botao: 'Criar a ficha', faz: 'cria' };
  if (ehData(b.buscou)) return { fala: 'Ninguém nasceu nesse dia. Confira, ou procure pelo nome.' };
  if (ehNumero(b.buscou)) return { fala: 'Ninguém com esse número. Confira, ou procure pelo nome.' };
  return { fala: `Nenhum ${bicho ? 'animal' : 'cadastro'} com esse nome. Confira como está escrito.` };
}
