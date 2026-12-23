import { partes } from '../../nucleo/tempo';
import type { Dia, Id } from '../../nucleo/tipos';
import { escreve } from '../numero';
import type { Ficha } from '../tipos';
import type { Feito, Meta, Pessoa } from './tipos';

/** O que falta para a pessoa, um passo de cada vez: primeiro a medida, depois o plano, depois pôr para valer. */
export type Passo = 'medir' | 'plano' | 'valer' | 'dia';
export const PASSOS: { v: Passo; t: string }[] = [{ v: 'medir', t: 'Falta medir' }, { v: 'plano', t: 'Falta o plano' }, { v: 'valer', t: 'Falta pôr para valer' }, { v: 'dia', t: 'Em dia' }];
/** O rascunho em aberto, venha ele no lugar do plano ou ao lado do que já vale. */
export const rascunhoDe = (p: Pessoa): { id: Id; kcal: number | null } | null => p.rascunho ?? (p.plano?.situacao === 'rascunho' ? p.plano : null);
export function passoDe(p: Pessoa): Passo {
  if (!p.ultima_avaliacao) return 'medir';
  if (rascunhoDe(p)) return 'valer';
  return p.plano ? 'dia' : 'plano';
}
const kcal = (n: number | null): string => (n === null ? '' : `, ${escreve(n, 0)} kcal`);
export function dizPlano(p: Pessoa): string {
  const r = rascunhoDe(p);
  if (p.plano?.situacao === 'valendo') return `Plano valendo${kcal(p.plano.kcal)}${r ? '. Outro em rascunho' : ''}`;
  return r ? `Rascunho${kcal(r.kcal)}` : 'Sem plano';
}
/** Quem foi medido há mais tempo vem primeiro, e quem nunca foi, antes de todos. */
export const pelaMedida = (a: Pessoa, b: Pessoa): number => (a.ultima_avaliacao?.quando ?? '').localeCompare(b.ultima_avaliacao?.quando ?? '') || a.paciente.nome.localeCompare(b.paciente.nome, 'pt');
/** Cada um no seu passo. Em cada passo, na ordem de quem espera há mais tempo. */
export function tabua(l: Pessoa[]): Record<Passo, Pessoa[]> {
  const r: Record<Passo, Pessoa[]> = { medir: [], plano: [], valer: [], dia: [] };
  for (const p of [...l].sort(pelaMedida)) r[passoDe(p)].push(p);
  return r;
}
/** A fila do dia de avaliação: já medido hoje sai dela, quem não veio vai para o fim. */
export function fila(l: Pessoa[], hoje: Dia, fuso: string, depois: Id[]): { faltam: Pessoa[]; feitas: Pessoa[] } {
  const feitas: Pessoa[] = [], faltam: Pessoa[] = [];
  for (const p of [...l].sort(pelaMedida)) (p.ultima_avaliacao && partes(p.ultima_avaliacao.quando, fuso).dia === hoje ? feitas : faltam).push(p);
  const vez = (p: Pessoa): number => depois.indexOf(p.paciente.id);
  return { faltam: [...faltam.filter((p) => vez(p) < 0), ...faltam.filter((p) => vez(p) >= 0).sort((a, b) => vez(a) - vez(b))], feitas };
}
/** Conta que não vai sair com o que se mede hoje nem aparece: oito linhas pedindo dobra só atrapalham quem está na balança. */
const PRECISA: Record<string, string[]> = { imc: ['peso', 'altura'], cintura_altura: ['cintura', 'altura'], cintura_quadril: ['cintura', 'quadril'], gordura_3: ['coxa'], gordura_7: ['coxa', 'axilar_media'], massa_magra: ['peso', 'coxa'], gasto_repouso: ['peso', 'altura'], gasto_dia: ['peso', 'altura', 'atividade'] };
/** A ficha só com o que se mede hoje: na academia ninguém tira oito dobras de trinta pessoas. Vazio é a ficha inteira. */
export function encurta(f: Ficha, campos: string[]): Ficha {
  const fica = f.partes.map((p) => ({ ...p, campos: p.campos.filter((c) => campos.includes(c.id)) })).filter((p) => p.campos.length);
  return fica.length ? { ...f, partes: fica, contas: f.contas.filter((c) => (PRECISA[c.id] ?? []).every((x) => campos.includes(x))) } : f;
}

export const MENOR = 500, MAIOR = 8000, PASSO = 50, POR_VEZ = 60;
export const cabe = (n: number): number => Math.max(MENOR, Math.min(MAIOR, n));
/** Arrastar anda de 50 em 50: menos que isso o plano não segue mesmo, porque o peso da comida anda de 5 em 5 g. */
export const redondo = (n: number): number => cabe(Math.round(n / PASSO) * PASSO);
/** Uma régua só para a turma toda, com folga dos lados, para comparar as pessoas de cima a baixo. */
export function eixo(v: (number | null)[]): { de: number; ate: number; marcas: number[] } {
  const n = v.filter((x): x is number => x !== null);
  const lo = n.length ? Math.min(...n) : 1400, hi = n.length ? Math.max(...n) : 2400;
  const de = Math.max(MENOR, Math.floor((lo - 350) / 100) * 100), ate = Math.min(MAIOR, Math.ceil((hi + 350) / 100) * 100);
  const passo = [200, 250, 500, 1000, 2000].find((p) => (ate - de) / p <= 7)!;
  return { de, ate, marcas: Array.from({ length: Math.floor(ate / passo) - Math.ceil(de / passo) + 1 }, (_, i) => (Math.ceil(de / passo) + i) * passo) };
}
export const naRegua = (e: { de: number; ate: number }, n: number): number => Math.max(0, Math.min(100, ((n - e.de) / (e.ate - e.de)) * 100));
export const daRegua = (e: { de: number; ate: number }, parte: number): number => redondo(e.de + Math.max(0, Math.min(1, parte)) * (e.ate - e.de));

export interface Linha { paciente: { id: Id; nome: string }; plano_id: Id; sugerida: number | null; falta: string | null; kcal: number | null; dentro: boolean; nota: string }
/** Quem já tem rascunho ou plano, e quem não tem medida para a conta, começa de fora: entrar é escolha de quem atende, não da tela. */
export function linhas(l: Pessoa[], metas: Meta[], so: Id[] | null, novoId: () => Id): Linha[] {
  const m = new Map(metas.map((x) => [x.paciente.id, x]));
  return [...l].sort((a, b) => a.paciente.nome.localeCompare(b.paciente.nome, 'pt')).map((p) => {
    const x = m.get(p.paciente.id), k = x?.kcal == null ? null : Math.round(x.kcal), r = rascunhoDe(p);
    return { paciente: p.paciente, plano_id: novoId(), sugerida: k, falta: x?.falta ?? null, kcal: k === null ? null : cabe(k), dentro: so ? so.includes(p.paciente.id) : !r && !p.plano && k !== null, nota: r ? 'já tem rascunho' : p.plano ? 'tem plano valendo' : '' };
  });
}
/** Lista grande vai em partes, na mesma ordem: repetir manda as mesmas partes e não faz plano em dobro. */
export function emPartes<T>(l: T[], n = POR_VEZ): T[][] {
  return Array.from({ length: Math.ceil(l.length / n) }, (_, i) => l.slice(i * n, i * n + n));
}
/** Quem tem aviso de alergia primeiro. */
export const avisadosAntes = (l: Feito[]): Feito[] => [...l].sort((a, b) => Number(b.avisos.length > 0) - Number(a.avisos.length > 0) || a.paciente.nome.localeCompare(b.paciente.nome, 'pt'));
/** "Alergia a leite: tem queijo": o que bateu com a ficha, uma vez cada. */
export function dizAvisos(a: { alimento: string; alergia: string }[]): string {
  const m = new Map<string, Set<string>>();
  for (const x of a) {
    const k = x.alergia.toLocaleLowerCase('pt');
    m.set(k, (m.get(k) ?? new Set()).add(x.alimento.split(',')[0]!.toLocaleLowerCase('pt')));
  }
  return [...m].map(([alergia, c]) => `Alergia a ${alergia}: tem ${[...c].join(', ')}`).join('. ');
}
/** Energia digitada. Aqui ponto é de milhar: "2.100" é dois mil e cem, e não dois. Vazio e texto sem número voltam ao modelo. */
export function leKcal(t: string): number | null {
  const n = t.split(',')[0]!.replace(/\D/g, '');
  return n ? cabe(Number(n)) : null;
}
