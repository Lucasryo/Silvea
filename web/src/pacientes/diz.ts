import type { Finalidade } from '../gestao/tipos';
import type { Dia, Id, Instante, PassoDaLinha } from '../nucleo/tipos';
import { MESES } from '../nucleo/tempo';

/** O começo do texto da consulta, sem os títulos das partes. */
export const semTitulos = (t: string | null): string => (t ?? '').replace(/(^|\s)(Queixa|Exame|Conduta|Orientações)(?=\s|$)/g, '$1').replace(/\s+/g, ' ').trim();

export type Marco = { tipo: 'atendimento' | 'receita' | 'documento'; id: Id; quando: Instante; quem: string | null; texto: string; situacao: string };
export const marcos = (l: PassoDaLinha[]): Marco[] => l.map((p) => ({ tipo: p.tipo, id: p.id, quando: p.quando, quem: p.profissional, texto: p.tipo === 'atendimento' ? semTitulos(p.resumo) : (p.resumo ?? ''), situacao: p.situacao }));

/**
 * O que é novo para quem abriu: tudo o que outra pessoa fez depois da última consulta dela, antes de hoje.
 * Sem consulta anterior desta pessoa, nada é marcado: para ela tudo é novo, e marcar tudo não ajuda.
 */
export function novos(m: Marco[], eu: string | null, hoje: Dia, dia: (q: Instante) => Dia): { ultima: Marco | null; ids: Set<Id> } {
  const ultima = eu ? (m.find((x) => x.tipo === 'atendimento' && x.quem === eu && dia(x.quando) < hoje) ?? null) : null;
  return { ultima, ids: new Set(ultima ? m.filter((x) => x.quando > ultima.quando && x.quem !== eu).map((x) => x.id) : []) };
}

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
export const mesEAno = (dia: Dia): string => `${MESES[+dia.slice(5, 7) - 1]} de ${dia.slice(0, 4)}`;

/** A pergunta inteira, para ler em voz alta no balcão. */
export const AUTORIZA: { v: Finalidade; t: string; pergunta: string }[] = [
  { v: 'mensagens', t: 'Mensagens da clínica', pergunta: 'Podemos mandar confirmação e avisos da consulta pelo celular?' },
  { v: 'campanhas', t: 'Campanhas', pergunta: 'Quer receber novidades e campanhas da clínica? Dá para sair quando quiser.' },
  { v: 'imagem', t: 'Uso de imagem', pergunta: 'Podemos fazer fotos do tratamento e guardar no prontuário?' },
  { v: 'pesquisa', t: 'Pesquisa', pergunta: 'Os dados podem ser usados em pesquisa, sem o nome aparecer?' },
  { v: 'gravacao', t: 'Ouvir a consulta', pergunta: 'Pode deixar o computador ouvir a consulta e escrever as anotações? O som não fica guardado.' },
];

/** O número vira (11) 90000-0004 enquanto a pessoa digita. */
export function telefone(t: string): string {
  const n = t.replace(/\D/g, '').slice(0, 11);
  if (n.length < 3) return n;
  const meio = n.length > 10 ? 7 : 6;
  return `(${n.slice(0, 2)}) ${n.slice(2, meio)}${n.length > meio ? `-${n.slice(meio)}` : ''}`;
}
export function cpf(t: string): string {
  const n = t.replace(/\D/g, '').slice(0, 11);
  return n.replace(/^(\d{3})(\d)/, '$1.$2').replace(/^(\d{3})\.(\d{3})(\d)/, '$1.$2.$3').replace(/\.(\d{3})(\d{1,2})$/, '.$1-$2');
}
