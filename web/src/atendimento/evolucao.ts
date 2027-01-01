/** A evolução como texto: partes, lacunas, o espelho e o que falta. Quem lê o que ela diz é `le.ts`, que desce depois da folha. */

export type ChaveParte = 'queixa' | 'exame' | 'conduta' | 'orienta';
/** A evolução é texto livre. Os títulos valem para o que já foi escrito com eles e para quem gosta de separar. */
export const PARTES: { k: ChaveParte; nome: string }[] = [
  { k: 'queixa', nome: 'Queixa' },
  { k: 'exame', nome: 'Exame' },
  { k: 'conduta', nome: 'Conduta' },
  { k: 'orienta', nome: 'Orientações' },
];
export const nomeDa = (k: ChaveParte): string => PARTES.find((p) => p.k === k)!.nome;

export interface Parte { k: ChaveParte; ini: number; fimTitulo: number; corpo: number; fim: number }
/** Acha as partes pelos títulos sozinhos na linha. */
export function partesDe(t: string): Parte[] {
  const l: Parte[] = [];
  for (const m of t.matchAll(/^(Queixa|Exame|Conduta|Orientações)[ \t]*$/gm)) {
    const fimTitulo = m.index + m[0].length;
    l.push({ k: PARTES.find((p) => p.nome === m[1])!.k, ini: m.index, fimTitulo, corpo: Math.min(t.length, fimTitulo + 1), fim: t.length });
  }
  l.forEach((p, i) => (p.fim = l[i + 1]?.ini ?? t.length));
  return l;
}

/** O texto de cada parte. O que ficou solto antes do primeiro título é queixa. */
export function conteudo(t: string): Record<ChaveParte, string> {
  const o: Record<ChaveParte, string> = { queixa: '', exame: '', conduta: '', orienta: '' };
  const p = partesDe(t);
  const solto = t.slice(0, p[0]?.ini ?? t.length).trim();
  for (const x of p) o[x.k] = [o[x.k], t.slice(x.corpo, x.fim).trim()].filter(Boolean).join('\n');
  if (solto) o.queixa = [solto, o.queixa].filter(Boolean).join('\n');
  return o;
}

/** Só espaço e título não é evolução. */
const liso = (t: string): string => t.replace(/\s+/g, ' ').trim();
/** Se o bloco inteiro já está escrito, sem contar espaço e linha a mais. */
export const jaEsta = (texto: string, bloco: string): boolean => liso(texto).includes(liso(bloco));
export const vazia = (t: string): boolean => !Object.values(conteudo(t)).some(Boolean);
/** Para ler: um bloco por título. Sem título, o texto inteiro num bloco só. */
export function blocos(t: string): { k: ChaveParte; nome: string; t: string }[] {
  const c = conteudo(t);
  if (!partesDe(t).length) return c.queixa ? [{ k: 'queixa', nome: '', t: c.queixa }] : [];
  return PARTES.filter((p) => c[p.k]).map((p) => ({ ...p, t: c[p.k] }));
}

/** Troca o texto de uma parte sem mexer nas outras. */
export function poeParte(t: string, k: ChaveParte, novo: string): string {
  const p = partesDe(t).find((x) => x.k === k);
  if (!p) return `${t.trimEnd()}${t.trim() ? '\n\n' : ''}${nomeDa(k)}\n${novo}`;
  return `${t.slice(0, p.fimTitulo)}\n${novo}${p.fim < t.length ? '\n\n' : ''}${t.slice(p.fim)}`;
}
/** Texto livre cresce embaixo. Texto com títulos cresce na parte certa. */
export function juntaParte(t: string, k: ChaveParte, mais: string): string {
  if (!partesDe(t).length) return t.trim() ? `${t}${t.endsWith('\n') ? '' : '\n'}${mais}` : mais;
  const a = conteudo(t)[k];
  return poeParte(t, k, a ? `${a}\n${mais}` : mais);
}

export type Trecho = [de: number, ate: number];
export const lacunas = (t: string): Trecho[] => [...t.matchAll(/_{3,}/g)].map((m) => [m.index, m.index + m[0].length]);
/** A próxima lacuna depois do cursor, dando a volta no fim. */
export function proximaLacuna(t: string, cursor: number, volta = false): Trecho | null {
  const l = lacunas(t);
  if (!l.length) return null;
  if (volta) return [...l].reverse().find((x) => x[1] < cursor) ?? l[l.length - 1]!;
  return l.find((x) => x[0] >= cursor && x[1] !== cursor) ?? l[0]!;
}

export type TipoAchado = 'receita' | 'retorno' | 'corpo' | 'alergia' | 'exame' | 'atestado' | 'encaminha' | 'conta';
export interface Achado {
  chave: string;
  tipo: TipoAchado;
  de: number;
  ate: number;
  titulo: string;
  texto: string;
  /** Dias do retorno ou do atestado. */
  dias?: number;
  regiao?: string;
  lado?: string | null;
  /** O texto não disse o lado: quem atende escolhe. */
  semLado?: boolean;
}

export interface Pedaco { t: string; tom: 'texto' | 'titulo' | 'lacuna' | 'achado' | 'feito' }
/** O espelho do texto: corta em título, lacuna, frase entendida e texto corrido. */
export function pedacos(t: string, achados: (Achado & { feito?: boolean })[]): Pedaco[] {
  const v: { de: number; ate: number; tom: Pedaco['tom'] }[] = partesDe(t).map((p) => ({ de: p.ini, ate: p.fimTitulo, tom: 'titulo' }));
  for (const [de, ate] of lacunas(t)) v.push({ de, ate, tom: 'lacuna' });
  for (const a of achados) v.push({ de: a.de, ate: a.ate, tom: a.feito ? 'feito' : 'achado' });
  v.sort((x, y) => x.de - y.de);
  const o: Pedaco[] = [];
  let p = 0;
  for (const x of v) {
    if (x.de < p) continue;
    if (x.de > p) o.push({ t: t.slice(p, x.de), tom: 'texto' });
    o.push({ t: t.slice(x.de, x.ate), tom: x.tom });
    p = x.ate;
  }
  // Sem este espaço invisível a última linha vazia não ganha altura.
  o.push({ t: `${t.slice(p)}\u200b`, tom: 'texto' });
  return o;
}

/** A barra que a pessoa abriu com `/`: onde começa e o que já digitou. */
export function barraEm(t: string, cursor: number): { de: number; ate: number; busca: string } | null {
  const m = /(^|\s)\/([^\s/]*)$/.exec(t.slice(0, cursor));
  return m ? { de: cursor - m[2]!.length - 1, ate: cursor, busca: m[2]! } : null;
}

const PEDIDO: Partial<Record<Achado['tipo'], string>> = { retorno: 'Retorno', atestado: 'Atestado', receita: 'Receita de', exame: 'Pedido de', alergia: 'Registrar alergia a' };
const emFalta = (a: Achado): string => `${PEDIDO[a.tipo] ?? `${a.titulo}:`} ${a.texto[0]!.toLowerCase()}${a.texto.slice(1)}`;
export interface Falta { tipo: 'lacuna' | 'texto' | 'receita' | 'achado' | 'ficha' | 'ia'; texto: string; acao: string; impede: boolean; /** Por que segura, ou o que ainda falta nela. */ porque?: string; /** Qual ficha, quando é uma. */ id?: string }
/** O que falta para encerrar, na ordem em que importa. Impedem a folha vazia e a ficha preenchida que ninguém guardou: depois de encerrar ela se perderia. */
export function faltas(t: string, pendentes: Achado[], rascunhos = 0, folha = 'Receita', fichas: { id: string; nome: string; falta: string }[] = [], semContar = false): Falta[] {
  const l: Falta[] = [];
  const n = lacunas(t).length;
  if (vazia(t)) l.push({ tipo: 'texto', texto: 'Evolução em branco', acao: 'Escrever', impede: true, porque: 'Sem ela não dá para encerrar' });
  for (const x of fichas) l.push({ tipo: 'ficha', id: x.id, texto: `${x.nome} sem guardar`, acao: x.falta ? 'Abrir' : 'Guardar', impede: true, porque: x.falta || 'Preenchida, e ainda fora do prontuário' });
  if (n) l.push({ tipo: 'lacuna', texto: n === 1 ? '1 lacuna no texto' : `${n} lacunas no texto`, acao: 'Completar', impede: false });
  if (rascunhos) l.push({ tipo: 'receita', texto: `${folha} sem assinar`, acao: 'Abrir', impede: false });
  const a = pendentes.filter((x) => x.tipo !== 'corpo' && x.tipo !== 'conta');
  if (a.length) l.push({ tipo: 'achado', texto: a.length === 1 ? emFalta(a[0]!) : `${a.length} pedidos escritos e não preparados`, acao: 'Ver', impede: false });
  if (semContar) l.push({ tipo: 'ia', texto: 'Contar que a IA ajudou', acao: 'Contei', impede: false, porque: 'O Conselho Federal de Medicina pede que o paciente saiba' });
  return l;
}
