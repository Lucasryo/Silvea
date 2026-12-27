import type { Contexto, Faz } from '../faz/entende';
import { semAcento } from '../nucleo/texto';
import type { Id } from '../nucleo/tipos';

/** Um atalho: um nome e de um a cinco pedidos, na ordem. `___` é o que a pessoa completa na hora. */
export interface Atalho { id: Id; nome: string; passos: string[] }
export const PASSOS_MAX = 5;
export const ATALHOS_MAX = 20;
export const LACUNA = '___';

export const temLacuna = (passos: string[]): boolean => passos.some((p) => p.includes(LACUNA));
/** O mesmo valor vale para todos os pedidos do atalho: "Marcar ___" e "Atestado para ___" são da mesma pessoa. */
export const completa = (passos: string[], valor: string): string[] => passos.map((p) => p.replaceAll(LACUNA, valor.trim()));

const LIGA = new Set(['de', 'da', 'do', 'das', 'dos', 'e']);
/** A frase que serviu para uma pessoa vira molde: o nome dela sai, para o atalho não marcar sempre a mesma. */
export function semNome(frase: string, nome: string): string {
  const dela = new Set(semAcento(nome).split(/\s+/).filter((x) => x.length > 1 && !LIGA.has(x)));
  if (!dela.size) return frase;
  const p = frase.split(/(\s+)/);
  const e = (x: string | undefined): boolean => dela.has(semAcento(x ?? '').replace(/[^\p{L}'-]/gu, ''));
  const i = p.findIndex(e);
  if (i < 0) return frase;
  let f = i;
  for (let j = i + 2; j < p.length && (e(p[j]) || LIGA.has(semAcento(p[j]!))); j += 2) if (e(p[j])) f = j;
  const fim = /[,.;!?]+$/.exec(p[f]!)?.[0] ?? '';
  return [...p.slice(0, i), LACUNA + fim, ...p.slice(f + 1)].join('');
}

/** Um nome curto, tirado do primeiro pedido, para quem não quis pensar em um. */
export function nomeDe(frase: string): string {
  const t = frase.replaceAll(LACUNA, ' ').replace(/[?.!]+$/, '').replace(/\s+/g, ' ').trim().replace(/(?:\s(?:para|pra|de|do|da|o|a|com|em|na|no|e))+$/i, '');
  const c = t.length <= 32 ? t : t.slice(0, 32).replace(/\s\S*$/, '');
  return c && c[0]!.toUpperCase() + c.slice(1);
}

type Pede = string | { faz: Faz; frase: string };
/** Cada pessoa fica com os pedidos que alcança. Conjunto que sobrou com um pedido só não é atalho. */
const CASA: { id: string; nome: string; passos: Pede[] }[] = [
  { id: '0192a000-0000-7000-8000-000000000001', nome: 'Começo do dia', passos: ['Quem vem hoje?', 'Próximo horário livre', 'O que está acabando?'] },
  { id: '0192a000-0000-7000-8000-000000000002', nome: 'Fim do dia', passos: ['Quem faltou hoje?', 'Quem falta confirmar amanhã?', 'Quanto entrou hoje?'] },
  { id: '0192a000-0000-7000-8000-000000000003', nome: 'Marcar com comprovante', passos: [{ faz: 'marcar', frase: 'Marcar ___ e emite o comprovante' }] },
  { id: '0192a000-0000-7000-8000-000000000004', nome: 'Dinheiro da semana', passos: ['Quanto entrou nesta semana?', 'Quanto saiu nesta semana?', 'Quem está devendo?'] },
  { id: '0192a000-0000-7000-8000-000000000005', nome: 'Atestado', passos: [{ faz: 'atestado', frase: 'Atestado de 2 dias para ___' }] },
  { id: '0192a000-0000-7000-8000-000000000006', nome: 'Pix da consulta', passos: [{ faz: 'pix', frase: 'Gera o Pix da consulta de ___' }] },
  { id: '0192a000-0000-7000-8000-000000000007', nome: 'Antes da consulta', passos: ['O que preciso saber de ___?'] },
  { id: '0192a000-0000-7000-8000-000000000008', nome: 'Dúvida de remédio', passos: ['Posso receitar dipirona para ___?'] },
];
export function prontos(pode: (x: Pede) => boolean, atesta: Contexto['atesta'] = 'dias'): Atalho[] {
  return CASA.map((a) => ({ id: a.id, nome: a.nome, passos: a.passos.filter(pode).map((p) => (typeof p === 'string' ? p : p.faz === 'atestado' && atesta === 'texto' ? 'Atestado para ___' : p.frase)) })).filter((a, i) => a.passos.length >= Math.min(2, CASA[i]!.passos.length));
}
