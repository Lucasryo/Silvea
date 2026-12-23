import { igual } from '../../nucleo/igual';
import { diaCurto, diaFalado, somaDias } from '../../nucleo/tempo';
import type { Dia } from '../../nucleo/tipos';
import type { Conta, Empresa, Pendencia, Resposta, Roteiro, Somas, TipoEmpresa, Vale } from './tipos';

export const DIZ: Record<Vale, string> = { sim: 'Certo', nao: 'A acertar', nao_se_aplica: 'Não se aplica' };
export type Respostas = Record<string, Resposta>;
export const porItem = (l: Resposta[]): Respostas => Object.fromEntries(l.map((r) => [r.item_id, r]));
export const itensDe = (r: Roteiro): Roteiro['grupos'][number]['itens'] => r.grupos.flatMap((g) => g.itens);

/** A mesma conta do servidor, para andar no dedo e sem internet: certo sobre certo mais a acertar. O resto fica de fora e aparece contado. */
function soma(ids: string[], r: Respostas): Somas {
  const n = { sim: 0, nao: 0, nao_se_aplica: 0, sem_resposta: 0 };
  for (const i of ids) n[r[i]?.vale ?? 'sem_resposta']++;
  return { ...n, conforme_pct: n.sim + n.nao ? Math.floor((100 * n.sim) / (n.sim + n.nao)) : null };
}
export const contaDe = (rot: Roteiro, r: Respostas): Conta => ({ ...soma(itensDe(rot).map((i) => i.id), r), por_grupo: rot.grupos.map((g) => ({ id: g.id, nome: g.nome, ...soma(g.itens.map((i) => i.id), r) })) });
/** Como o servidor guarda: sem espaço sobrando, e quem e até quando só no que falta acertar. */
export const limpas = (r: Respostas): Resposta[] => Object.values(r).map((x) => ({ item_id: x.item_id, vale: x.vale, nota: x.nota?.trim() || null, quem: (x.vale === 'nao' && x.quem?.trim()) || null, ate: x.vale === 'nao' ? x.ate : null }));
export const pct = (n: number | null): string => (n === null ? '' : `${Math.round(n)}%`);
/** O que ainda falta dizer de um item a acertar. Sem os dois a visita não fecha. */
export function falta(r: Resposta | undefined): string {
  if (r?.vale !== 'nao') return '';
  return (r.quem?.trim().length ?? 0) < 2 ? (r.ate ? 'Falta quem' : 'Falta quem e até quando') : r.ate ? '' : 'Falta até quando';
}
/** O próximo sem resposta depois deste, e quando acaba, o primeiro que ficou para trás. */
export function proximo(ids: string[], r: Respostas, de: string): string | null {
  const i = ids.indexOf(de);
  return [...ids.slice(i + 1), ...ids.slice(0, Math.max(0, i))].find((x) => !r[x]) ?? null;
}
/** Comparado com a visita de antes, item a item. */
export function mudou(antes: Respostas, r: Respostas, id: string): 'melhorou' | 'piorou' | null {
  const [a, b] = [antes[id]?.vale, r[id]?.vale];
  return a === 'nao' && b === 'sim' ? 'melhorou' : a === 'sim' && b === 'nao' ? 'piorou' : null;
}

export interface Escrito { dia: Dia; respostas: Respostas; texto: string }
export interface Choque { item: string; meu: Resposta | null; dele: Resposta | null }
/**
 * Dois aparelhos na mesma visita, ou um que ficou sem rede. O que só um lado mexeu entra sozinho. O que os dois mudaram
 * fica com o daqui e aparece para a pessoa escolher. Texto diferente dos dois lados fica com os dois.
 */
export function junta(base: Escrito, meu: Escrito, dele: Escrito): { fica: Escrito; choques: Choque[] } {
  const um = <T>(b: T, m: T, d: T): T => (igual(m, b) ? d : m);
  const respostas: Respostas = {};
  const choques: Choque[] = [];
  for (const i of new Set([...Object.keys(base.respostas), ...Object.keys(meu.respostas), ...Object.keys(dele.respostas)])) {
    const [b, m, d] = [base.respostas[i] ?? null, meu.respostas[i] ?? null, dele.respostas[i] ?? null];
    const v = um(b, m, d);
    if (v) respostas[i] = v;
    if (!igual(m, b) && !igual(d, b) && !igual(m, d)) choques.push({ item: i, meu: m, dele: d });
  }
  const [b, m, d] = [base.texto, meu.texto, dele.texto];
  const texto = m === b || m === d ? d : d === b ? m : d.includes(m) ? d : m.includes(d) ? m : `${d}\n\n${m}`;
  return { fica: { dia: um(base.dia, meu.dia, dele.dia), respostas, texto }, choques };
}
/** O que está aqui e não está no que o servidor guardou: a visita fechou em outro aparelho antes de isto subir. */
export function sobrou(meu: Escrito, dele: Escrito): Choque[] {
  return Object.keys(meu.respostas).filter((i) => !igual(meu.respostas[i], dele.respostas[i] ?? null)).map((item) => ({ item, meu: meu.respostas[item]!, dele: dele.respostas[item] ?? null }));
}

export const ATALHOS = [7, 15, 30];
export const prazoEm = (dia: Dia, n: number): Dia => somaDias(dia, n);
const entre = (a: Dia, b: Dia): number => Math.round((Date.parse(b) - Date.parse(a)) / 86_400_000);
/** "venceu há 12 dias", "vence amanhã", "em 9 dias": o prazo contra hoje. */
export function dizPrazo(ate: Dia, hoje: Dia): string {
  const n = entre(hoje, ate);
  return n < -1 ? `venceu há ${-n} dias` : n === -1 ? 'venceu ontem' : n === 0 ? 'vence hoje' : n === 1 ? 'vence amanhã' : `em ${n} dias`;
}
export interface No { dia: Dia; nome: string; diz: string; tom: 'passou' | 'hoje' | 'vem'; itens: Pendencia[]; /** Quanto a linha estica até o próximo nó. */ vao: number }
/** Os prazos na linha do tempo. Hoje entra sempre, mesmo vazio: é dele que se mede o resto. O vão cresce com a distância, sem fugir da tela. */
export function noTempo(l: Pendencia[], hoje: Dia): No[] {
  const m = new Map<Dia, Pendencia[]>([[hoje, []]]);
  for (const p of l) m.set(p.ate, [...(m.get(p.ate) ?? []), p]);
  const dias = [...m.keys()].sort();
  return dias.map((dia, i) => {
    const longe = i + 1 < dias.length ? entre(dia, dias[i + 1]!) : 0;
    const nome = diaFalado(dia, hoje);
    return { dia, nome: nome.includes(',') ? diaCurto(dia) : nome, diz: dia === hoje ? '' : dizPrazo(dia, hoje), tom: dia < hoje ? 'passou' : dia === hoje ? 'hoje' : 'vem', itens: m.get(dia)!, vao: Math.round(Math.min(44, 8 + Math.log2(1 + longe) * 7)) };
  });
}
/** O vencido na frente, depois a visita que ficou no meio, depois quem não se vê há mais tempo. Encerrada no fim. */
export function emOrdem(l: Empresa[]): Empresa[] {
  const v = (e: Empresa): [number, number, number, string] => [e.situacao === 'encerrada' ? 1 : 0, -e.vencidas, e.ultima_visita?.situacao === 'rascunho' ? 0 : 1, e.ultima_visita?.dia ?? ''];
  return [...l].sort((a, b) => {
    const [x, y] = [v(a), v(b)];
    return x[0] - y[0] || x[1] - y[1] || x[2] - y[2] || x[3].localeCompare(y[3]) || a.nome.localeCompare(b.nome, 'pt');
  });
}
/** O roteiro que o tipo da empresa pede. Quem não tem um escolhe na hora. */
export const roteiroDe = (l: Roteiro[], t: TipoEmpresa): Roteiro | undefined => l.find((r) => r.tipos.includes(t));
/** Nomes já usados nesta visita e nas pendências da empresa, os mais usados primeiro, para escolher em vez de escrever. */
export function gente(r: Respostas, p: Pendencia[], mais: (string | null)[]): string[] {
  const m = new Map<string, { t: string; n: number }>();
  for (const x of [...Object.values(r).map((y) => y.quem), ...p.map((y) => y.quem), ...mais]) {
    const t = x?.trim();
    if (!t) continue;
    const k = t.toLocaleLowerCase('pt');
    m.set(k, { t: m.get(k)?.t ?? t, n: (m.get(k)?.n ?? 0) + 1 });
  }
  return [...m.values()].sort((a, b) => b.n - a.n).slice(0, 5).map((x) => x.t);
}
