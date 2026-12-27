import type { Finalidade } from '../gestao/tipos';
import type { Dia } from '../nucleo/tipos';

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

/** O número vira (11) 90000-0004 enquanto a pessoa digita. Começando com +, é de outro país e fica como foi escrito. */
export function telefone(t: string): string {
  if (/^\s*\+/.test(t)) return `+${t.replace(/^\s*\+/, '').replace(/[^\d ()-]/g, '').slice(0, 20)}`;
  let n = t.replace(/\D/g, '');
  if (/^0[358]00/.test(n)) return n.slice(0, 11).replace(/^(\d{4})(\d{1,3})(\d*)$/, (_, a: string, b: string, c: string) => [a, b, c].filter(Boolean).join(' '));
  // O 55 do país e o zero da operadora não fazem parte do número.
  if (/^55\d{10,11}$/.test(n)) n = n.slice(2);
  else if (/^0\d{10,11}$/.test(n)) n = n.slice(1);
  n = n.slice(0, 11);
  if (n.length < 3) return n;
  const meio = n.length > 10 ? 7 : 6;
  return `(${n.slice(0, 2)}) ${n.slice(2, meio)}${n.length > meio ? `-${n.slice(meio)}` : ''}`;
}
const DDDS = new Set('11 12 13 14 15 16 17 18 19 21 22 24 27 28 31 32 33 34 35 37 38 41 42 43 44 45 46 47 48 49 51 53 54 55 61 62 63 64 65 66 67 68 69 71 73 74 75 77 79 81 82 83 84 85 86 87 88 89 91 92 93 94 95 96 97 98 99'.split(' '));
export const TELEFONE_PEDE = 'Use o DDD e 8 ou 9 números. De outro país, comece com +.';
/** A mesma regra do servidor, em `nucleo/src/registros.rs`: o telefone que dá para discar. */
export function telefoneCerto(t: string): boolean {
  const x = t.trim();
  let n = x.replace(/[a-zà-ú].*$/i, '').replace(/\D/g, '');
  if (x.startsWith('+') && !n.startsWith('55')) return n.length >= 8 && n.length <= 15;
  if (/^55\d{10,11}$/.test(n)) n = n.slice(2);
  else if (/^0\d{10,11}$/.test(n)) n = n.slice(1);
  return DDDS.has(n.slice(0, 2)) && (n.length === 11 ? n[2] === '9' : n.length === 10 && n[2]! >= '2');
}
/** Para o `tel:` do link. O + de outro país vai junto. */
export const disca = (t: string): string => t.replace(/[^\d+]/g, '');
export function cpf(t: string): string {
  const n = t.replace(/\D/g, '').slice(0, 11);
  return n.replace(/^(\d{3})(\d)/, '$1.$2').replace(/^(\d{3})\.(\d{3})(\d)/, '$1.$2.$3').replace(/\.(\d{3})(\d{1,2})$/, '.$1-$2');
}
