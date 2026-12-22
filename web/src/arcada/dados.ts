/** As contas da arcada, sem tela: o que cada dente tem, os caminhos por regra visível, as visitas e os preços. */
import { lista, plural, semAcento } from '../nucleo/texto';
import type { Centavos, DenteApi, FaceDente, Id, PassoArcada, Procedimento, TipoCaminho } from '../nucleo/tipos';
import type { NomeIcone } from '../pecas/icones';

export const NOMES = ['', 'incisivo central', 'incisivo lateral', 'canino', 'primeiro pré-molar', 'segundo pré-molar', 'primeiro molar', 'segundo molar', 'siso'];
export const CIMA = [18, 17, 16, 15, 14, 13, 12, 11, 21, 22, 23, 24, 25, 26, 27, 28];
export const BAIXO = [48, 47, 46, 45, 44, 43, 42, 41, 31, 32, 33, 34, 35, 36, 37, 38];
export const TODOS = [...CIMA, ...BAIXO];
export const FACES: FaceDente[] = ['O', 'V', 'L', 'M', 'D'];
export type Marca = 'falta' | 'polpa' | 'trinca' | 'canal' | 'coroa' | 'impl' | 'ponte';
export const MARCAS: Marca[] = ['falta', 'polpa', 'trinca', 'canal', 'coroa', 'impl', 'ponte'];
export type Dente = DenteApi;
export type Dentes = Record<string, Dente>;

/** O lado direito da pessoa é positivo. O modelo só guarda esse lado; o outro é o espelho. */
export const sinal = (n: number): 1 | -1 => (n < 20 || n > 40 ? 1 : -1);
export const molde = (n: number): number => (n < 30 ? 10 : 40) + (n % 10);
export const alta = (t: string): string => (t ? t[0]!.toUpperCase() + t.slice(1) : t);
export function faceNome(f: FaceDente, n: number): string {
  if (f === 'O') return n % 10 < 4 ? 'incisal' : 'oclusal';
  if (f === 'L') return n < 30 ? 'palatina' : 'lingual';
  return { V: 'vestibular', M: 'mesial', D: 'distal' }[f];
}
export const conta = (t: Dente | undefined, e: 'carie' | 'rest'): number => Object.values(t?.f ?? {}).filter((v) => v === e).length;
export function vizinhos(n: number): number[] {
  const l = n < 30 ? CIMA : BAIXO;
  const i = l.indexOf(n);
  return [l[i - 1], l[i + 1]].filter((v) => v !== undefined);
}
export const lugar = (n: number): string => `${n < 30 ? 'em cima' : 'embaixo'}, à ${sinal(n) > 0 ? 'direita' : 'esquerda'}`;
export const simples = (n: number): string => `dente ${n % 10 < 4 ? 'da frente' : 'de trás'}, ${lugar(n)}`;
export const DIZ: Record<string, string> = { falta: 'ausente', polpa: 'nervo atingido', trinca: 'quebrado', carie: 'cárie', rest: 'restaurado', canal: 'canal feito', coroa: 'coroa', impl: 'implante', ponte: 'ponte', ok: 'sem alteração' };

/** O que o dente tem, em uma linha. */
export function resumo(n: number, t: Dente | undefined): string {
  if (!t) return '';
  const quais = (e: string): string[] => FACES.filter((f) => t.f?.[f] === e).map((f) => faceNome(f, n));
  const l: string[] = [];
  if (t.falta && !t.impl && !t.ponte) return 'ausente';
  if (t.impl) return t.coroa ? 'implante com coroa' : 'implante';
  if (t.ponte) return 'ponte';
  const c = quais('carie');
  const r = quais('rest');
  if (c.length) l.push(`cárie ${lista(c)}`);
  if (t.trinca) l.push('quebrado');
  if (t.polpa) l.push('nervo atingido');
  if (r.length) l.push(`restaurado, ${lista(r)}`);
  if (t.canal && t.coroa) l.push('canal e coroa');
  else if (t.canal) l.push('canal feito');
  else if (t.coroa) l.push('coroa');
  return l.join(', ');
}
/** Siso ausente não pede nada. Falta que já tem implante ou ponte também não. */
export function precisa(n: number, t: Dente | undefined): boolean {
  if (!t) return false;
  if (t.falta) return n % 10 < 8 && !t.impl && !t.ponte;
  return Boolean(t.trinca || t.polpa || conta(t, 'carie'));
}
export function icone(t: Dente): { nome: NomeIcone; tom: 'critico' | 'atencao' | 'neutro' } {
  if (t.falta) return { nome: 'x', tom: 'neutro' };
  if (t.polpa) return { nome: 'raio', tom: 'critico' };
  if (t.trinca) return { nome: 'trinca', tom: 'atencao' };
  return { nome: 'ponto', tom: 'critico' };
}

export type Certeza = 'alta' | 'média';
export interface Caminho { k: TipoCaminho; porque: string; certeza?: Certeza }
/**
 * A ordem e o motivo de cada caminho, por regra que a pessoa consegue ler. Só usa o que está marcado na boca:
 * do que não foi anotado, diz que não foi anotado.
 */
export function caminhos(n: number, t: Dente | undefined, boca: Dentes = {}): Caminho[] {
  if (!t) return [];
  const c = conta(t, 'carie');
  if (t.falta) {
    if (!precisa(n, t)) return [];
    const v = vizinhos(n);
    const tem = v.filter((x) => boca[x]?.falta);
    const mexidos = v.filter((x) => !boca[x]?.falta && resumo(x, boca[x]));
    const osDois = `o ${v.join(' e o ')}`;
    const estado = tem.length ? `O ${tem.join(' e o ')} também falta.` : mexidos.length ? `${alta(mexidos.map((x) => `o ${x} tem ${resumo(x, boca[x])}`).join(' e '))}.` : `${alta(osDois)} estão sem nada anotado.`;
    return [
      { k: 'impl', porque: `Não mexe nos vizinhos. ${estado}`, certeza: 'média' },
      ...(v.length === 2 && !tem.length ? [{ k: 'ponte' as const, porque: `Leva menos tempo, mas desgasta ${osDois}.` }] : []),
      { k: 'espera', porque: 'Não custa nada hoje. Os vizinhos podem inclinar para o espaço.' },
    ];
  }
  if (t.polpa) return [{ k: 'canal', porque: 'O nervo foi atingido. Trata por dentro e protege por fora.', certeza: 'alta' }, { k: 'extr', porque: 'Se a raiz não puder ser salva.' }];
  if (c > 2) return [{ k: 'coroa', porque: `${c} faces com cárie: sobra pouco dente para segurar a restauração.`, certeza: 'média' }, { k: 'rest', porque: 'Guarda mais dente, com mais chance de quebrar.' }];
  if (c) return [{ k: 'rest', porque: `Cárie em ${c === 1 ? 'uma face só' : 'duas faces'}, sem nervo atingido.`, certeza: 'alta' }, { k: 'coroa', porque: 'Se a cárie for mais funda do que parece.' }];
  if (t.trinca) return [{ k: 'rest', porque: 'Quebra sem nervo atingido.', certeza: 'média' }, { k: 'coroa', porque: 'Se a quebra passar do meio do dente.' }];
  return [];
}

interface Etapa { nome: string; /** Quantas visitas depois da primeira. */ depois: number; nota?: string }
/** `preco` é o nome na tabela da clínica. Sem ele, vale a soma das etapas, como o servidor faz. */
export const TRAT: Record<TipoCaminho, { nome: string; preco: string; dura: string; comeca: number; etapas: Etapa[] }> = {
  rest: { nome: 'Restauração', preco: 'Restauração', dura: 'Uma visita', comeca: 1, etapas: [{ nome: 'Restauração', depois: 0 }] },
  canal: { nome: 'Canal e coroa', preco: 'Canal e coroa', dura: 'Duas visitas', comeca: 2, etapas: [{ nome: 'Tratamento de canal', depois: 0 }, { nome: 'Coroa', depois: 1 }] },
  coroa: { nome: 'Coroa', preco: 'Coroa', dura: 'Uma visita', comeca: 2, etapas: [{ nome: 'Coroa', depois: 0 }] },
  impl: { nome: 'Implante', preco: 'Implante e coroa', dura: 'Duas visitas, com meses entre elas', comeca: 2, etapas: [{ nome: 'Implante', depois: 0 }, { nome: 'Coroa do implante', depois: 2, nota: 'Depois que o osso cicatrizar' }] },
  ponte: { nome: 'Ponte', preco: 'Ponte de três dentes', dura: 'Duas visitas', comeca: 2, etapas: [{ nome: 'Preparo da ponte', depois: 0 }, { nome: 'Ponte', depois: 1 }] },
  extr: { nome: 'Extração', preco: 'Extração', dura: 'Uma visita', comeca: 2, etapas: [{ nome: 'Extração', depois: 0 }] },
  espera: { nome: 'Esperar', preco: '', dura: 'Rever na próxima consulta', comeca: 1, etapas: [] },
};
/** Nulo quando a clínica não tem o preço, ou quando quem está na tela não pode ver a tabela. */
export interface Preco { total: Centavos | null; etapas: (Centavos | null)[] }
export function preco(p: Pick<PassoArcada, 'k' | 'procedimento_id'>, tabela: Procedimento[] | null): Preco {
  const T = TRAT[p.k];
  if (!T.etapas.length) return { total: 0, etapas: [] };
  const de = (nome: string): Centavos | null => tabela?.find((x) => x.ativo !== false && semAcento(x.nome) === semAcento(nome))?.preco ?? null;
  const partes = T.etapas.map((e) => de(e.nome));
  const inteiro = p.procedimento_id ? (tabela?.find((x) => x.id === p.procedimento_id)?.preco ?? null) : de(T.preco);
  const soma = partes.every((v) => v !== null) ? partes.reduce<number>((s, v) => s + v!, 0) : null;
  const total = inteiro ?? soma;
  // O preço inteiro não diz quanto é de cada etapa: ele fica todo na primeira.
  return { total, etapas: total !== null && total === soma ? partes : T.etapas.map((_, i) => (i === 0 ? total : null)) };
}

export interface Feito { n: number; k: TipoCaminho; j: number; nome: string; nota: string; val: Centavos | null; id: PassoArcada['id'] }
export interface Visita { it: Feito[]; val: Centavos; semPreco: number }
/** O plano em visitas. Visita vazia some, então a conta é sempre 1, 2, 3. */
export function visitas(plano: PassoArcada[], tabela: Procedimento[] | null): Visita[] {
  const m = new Map<number, Visita>();
  for (const p of plano) {
    if (p.fora) continue;
    const pr = preco(p, tabela);
    TRAT[p.k].etapas.forEach((e, j) => {
      const q = (p.visita ?? 1) + e.depois;
      const v = m.get(q) ?? { it: [], val: 0, semPreco: 0 };
      const val = pr.etapas[j] ?? null;
      v.it.push({ n: p.n, k: p.k, j, nome: e.nome, nota: e.nota ?? '', val, id: p.id });
      v.val += val ?? 0;
      if (pr.total === null && j === 0) v.semPreco++;
      m.set(q, v);
    });
  }
  return [...m.entries()].sort((a, b) => a[0] - b[0]).map((x) => x[1]);
}
export const ORDINAL = ['Hoje', 'Primeira visita', 'Segunda visita', 'Terceira visita', 'Quarta visita', 'Quinta visita', 'Sexta visita'];
export const nomeVisita = (k: number): string => ORDINAL[k] ?? `Visita ${k}`;

/** Como o dente aparece depois de uma etapa. `nova`, 2 e meio existem só na tela. */
export interface Visto { f: Partial<Record<FaceDente, 'carie' | 'rest' | 'nova'>>; falta: boolean; polpa: boolean; trinca: 0 | 1 | 2; canal: 0 | 1 | 2; coroa: 0 | 1 | 2; impl: boolean; ponte: boolean }
export const olha = (t: Dente | undefined): Visto => ({ f: { ...t?.f }, falta: Boolean(t?.falta), polpa: Boolean(t?.polpa), trinca: t?.trinca ? 1 : 0, canal: t?.canal ? 1 : 0, coroa: t?.coroa || (t?.ponte && t.falta) ? 1 : 0, impl: Boolean(t?.impl), ponte: Boolean(t?.ponte) });
export type Boca = Record<number, Visto>;
export const bocaDe = (d: Dentes): Boca => Object.fromEntries(TODOS.map((n) => [n, olha(d[n])]));
export function aplica(b: Boca, n: number, k: TipoCaminho, j: number): void {
  const t = (b[n] = { ...b[n]!, f: { ...b[n]!.f } });
  const cobre = (x: Visto): void => {
    x.coroa = 2;
    x.f = {};
    x.trinca = 0;
  };
  if (k === 'rest') {
    for (const f of FACES) if (t.f[f] === 'carie') t.f[f] = 'nova';
    if (t.trinca) t.trinca = 2;
  } else if (k === 'canal' && j === 0) {
    t.canal = 2;
    t.polpa = false;
  } else if (k === 'canal' || k === 'coroa') cobre(t);
  else if (k === 'impl') {
    if (j === 0) t.impl = true;
    else t.coroa = 2;
  } else if (k === 'extr') t.falta = true;
  else if (k === 'ponte' && j === 1) {
    t.coroa = 2;
    t.ponte = true;
    for (const v of vizinhos(n)) if (!b[v]!.falta) cobre((b[v] = { ...b[v]!, f: {} }));
  }
}
/** O que mostrar na fileira: pede cuidado, ficou novo, já tinha algo. */
export function tomDe(n: number, t: Visto): 'pede' | 'novo' | 'tem' | '' {
  if (t.coroa === 2 || t.canal === 2 || t.trinca === 2 || Object.values(t.f).includes('nova')) return 'novo';
  if (t.falta) return t.impl ? (t.coroa ? 'tem' : 'novo') : t.ponte || n % 10 === 8 ? 'tem' : 'pede';
  if (t.trinca || t.polpa || Object.values(t.f).includes('carie')) return 'pede';
  return t.coroa || t.canal || Object.keys(t.f).length ? 'tem' : '';
}

/** O que cada etapa faz, em língua de paciente. */
export function conversa(x: Pick<Feito, 'n' | 'k' | 'j'>, t: Dente | undefined): string {
  switch (x.k) {
    case 'rest': return t?.trinca && !conta(t, 'carie') ? 'Refazer a parte quebrada' : 'Limpar e fechar a cárie';
    case 'canal': return x.j ? 'Colocar a coroa' : 'Tratar o dente por dentro';
    case 'coroa': return 'Cobrir o dente com uma coroa';
    case 'impl': return x.j ? 'Colocar o dente novo no pino' : 'Colocar o pino do dente novo';
    case 'ponte': return x.j ? 'Encaixar a ponte de três dentes' : 'Preparar os dois vizinhos';
    case 'extr': return 'Tirar o dente';
    case 'espera': return 'Esperar e rever';
  }
}
export function queixa(t: Dente): string {
  return t.falta ? 'Falta um dente' : t.polpa ? 'O nervo foi atingido' : t.trinca ? 'Um dente quebrou' : 'Tem uma cárie';
}
const NUM = ['', 'Um', 'Dois', 'Três', 'Quatro', 'Cinco', 'Seis', 'Sete', 'Oito'];
export const manchete = (n: number): string => (n ? `${NUM[n] ?? n} ${n === 1 ? 'dente pede' : 'dentes pedem'} cuidado.` : 'Boca em dia.');
export const nVisitas = (n: number): string => plural(n, 'visita', 'visitas');

/** Só o que tem valor: dente sem nada marcado não ocupa lugar. */
export function enxuga(d: Dentes): Dentes {
  const r: Dentes = {};
  for (const [n, t] of Object.entries(d)) {
    const x: Dente = {};
    if (t.f && Object.keys(t.f).length) x.f = { ...t.f };
    for (const m of MARCAS) if (t[m]) x[m] = 1;
    if (t.nota?.trim()) x.nota = t.nota.trim();
    if (Object.keys(x).length) r[n] = x;
  }
  return r;
}
/** Caminho que não serve mais para o que o dente tem sai do plano. Extração pedida à mão fica enquanto há dente. */
export const doPlano = (dentes: Dentes, plano: PassoArcada[]): PassoArcada[] =>
  plano.filter((p) => caminhos(p.n, dentes[p.n], dentes).some((c) => c.k === p.k) || (p.k === 'extr' && !dentes[p.n]?.falta));
export const novoPasso = (id: Id, n: number, k: TipoCaminho): PassoArcada => ({ id, n, k, ...(k !== 'espera' && { visita: TRAT[k].comeca }) });
