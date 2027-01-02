import type { Finalidade } from '../gestao/tipos';
import type { Dia } from '../nucleo/tipos';

import { telefoneLido } from './telefone';

export { separaFone, telefone } from './telefone';

/** O começo do texto da consulta, sem os títulos das partes. */
export const semTitulos = (t: string | null): string => (t ?? '').replace(/(^|\s)(Queixa|Exame|Conduta|Orientações)(?=\s|$)/g, '$1').replace(/\s+/g, ' ').trim();

/** "há 3 dias", "há 2 meses", "há 1 ano". */
export function faz(dia: Dia, hoje: Dia): string {
  const n = Math.round((Date.parse(hoje) - Date.parse(dia)) / 86_400_000);
  if (n <= 0) return 'hoje';
  if (n === 1) return 'ontem';
  if (n < 31) return `há ${n} dias`;
  if (n < 365) return Math.round(n / 30.4) === 1 ? 'há 1 mês' : `há ${Math.round(n / 30.4)} meses`;
  const a = Math.floor(n / 365);
  return a === 1 ? 'há 1 ano' : `há ${a} anos`;
}

/** A pergunta inteira, para ler em voz alta no balcão. */
export const AUTORIZA: { v: Finalidade; t: string; pergunta: string }[] = [
  { v: 'mensagens', t: 'Mensagens da clínica', pergunta: 'Podemos mandar confirmação e avisos da consulta pelo celular?' },
  { v: 'campanhas', t: 'Campanhas', pergunta: 'Quer receber novidades e campanhas da clínica? Dá para sair quando quiser.' },
  { v: 'imagem', t: 'Uso de imagem', pergunta: 'Podemos fazer fotos do tratamento e guardar no prontuário?' },
  { v: 'pesquisa', t: 'Pesquisa', pergunta: 'Os dados podem ser usados em pesquisa, sem o nome aparecer?' },
  { v: 'gravacao', t: 'Ouvir a consulta', pergunta: 'Pode deixar o computador ouvir a consulta e escrever as anotações? O som não fica guardado.' },
];

export const TELEFONE_PEDE = 'Use o DDD e 8 ou 9 números. De outro país, comece com +.';
/** O telefone que dá para discar. */
export const telefoneCerto = (t: string): boolean => telefoneLido(t) !== null;
/** Para o `tel:` do link. O + de outro país vai junto, e o recado escrito depois do número não. */
export const disca = (t: string): string => (/^\s*\+/.test(t) ? '+' : '') + (/^\s*\+55/.test(t) ? t.replace(/\D/g, '') : (telefoneLido(t) ?? t.replace(/\D/g, '')));
export function cpf(t: string): string {
  const n = t.replace(/\D/g, '').slice(0, 11);
  return n.replace(/^(\d{3})(\d)/, '$1.$2').replace(/^(\d{3})\.(\d{3})(\d)/, '$1.$2.$3').replace(/\.(\d{3})(\d{1,2})$/, '.$1-$2');
}
