import { le, pede } from '../nucleo/api';
import { uuid7 } from '../nucleo/id';
import type { Dia, Id, Instante } from '../nucleo/tipos';

/** O contrato da última parte de docs/API-AREAS.md em tipos. */
export type Turno = 'manha' | 'tarde' | 'noite';
export interface Gente { id: Id; nome: string }
export interface Faixa { de: number; ate: number }
export interface Norma { id: string; nome: string; assunto: string; situacao: string; conferida_em: Dia; endereco: string }
export interface Leitura {
  id: Id; aparelho_id: Id; quando: Instante; dia: Dia; turno: Turno; atual: number; minima: number | null; maxima: number | null; faixa: Faixa | null; fora: boolean;
  nota: string | null; por: Gente; corrige: Id | null; motivo: string | null; corrigida_por: Id | null; ocorrencia_id: Id | null;
}
export type TipoAparelho = 'geladeira_vacina' | 'geladeira_medicamento' | 'freezer' | 'ambiente' | 'autoclave' | 'outro';
export interface DoTurno { turno: Turno; comecou: boolean; falta: boolean; leitura: Leitura | null }
export interface Aparelho {
  id: Id; nome: string; onde: string | null; tipo: TipoAparelho; faixa: Faixa | null; turnos: Turno[]; todo_dia: boolean; calibrado_ate: Dia | null; revisado_ate: Dia | null;
  ativo: boolean; hoje: DoTurno[]; versao: number;
}
export interface Sugestao { tipo: TipoAparelho; faixa: Faixa; turnos: Turno[]; porque: string; normas: Norma[]; onde: string[] }
export interface Aparelhos { itens: Aparelho[]; turno: Turno; sugestoes: Sugestao[] }
export interface Ocorrencia {
  id: Id; o_que: string; origem: 'leitura' | 'lista' | 'ciclo' | 'pessoa'; aparelho_id: Id | null; aparelho: string | null; ciclo_id: Id | null; lote: number | null; aberta_em: Instante; por: Gente;
  acao: string | null; responsavel: Gente | null; prazo: Dia | null; atrasada: boolean; conferida: { por: Gente; quando: Instante; como_ficou: string } | null;
  situacao: 'aberta' | 'andando' | 'fechada'; leituras: Leitura[]; versao: number;
  /** A leitura que vale agora neste aparelho. */
  ultima?: Leitura | null;
  /** A leitura que abriu a ocorrência estava errada, e alguém a corrigiu. */
  corrigida?: { atual: number; motivo: string } | null;
}
export interface Ocorrencias { itens: Ocorrencia[]; cursor: Id | null; equipe: Gente[] }
export type Sinal = 'sim' | 'nao' | 'nao_se_aplica';
export interface ItemRoteiro { id: string; texto: string; onde?: string | null }
export interface Ultima { id: Id; quando: Instante; por: Gente; sim: number; nao: number; por_cento: number | null }
export interface Roteiro { id: string; nome: string; da_casa: boolean; vale: string | null; norma: Norma | null; cada_dias: number | null; itens: ItemRoteiro[]; ativo: boolean; versao: number; ultima?: Ultima | null }
export interface Resposta extends Ultima { lista: string; nome: string; itens: (ItemRoteiro & { resposta: Sinal; nota: string | null; ocorrencia_id: Id | null })[] }
export type TipoPapel = 'alvara' | 'licenca' | 'conselho' | 'cnes' | 'seguro' | 'certificado' | 'contrato' | 'manutencao' | 'pragas' | 'agua' | 'residuos' | 'treinamento' | 'outro';
export interface Papel { id: Id; nome: string; tipo: TipoPapel; numero: string | null; onde: string | null; vence_em: Dia; faltam: number; aviso: 'vencido' | '7' | '30' | '60' | null; ativo: boolean; versao: number }
/** O que se escreve num papel. */
export type NoPapel = Pick<Papel, 'nome' | 'numero' | 'onde'> & { tipo: TipoPapel | null; vence_em: Dia | null };
/**
 * Outra pessoa guardou o mesmo papel no meio. O que esta não tocou passa a ser o que está lá, o que digitou fica, e
 * `troca` diz onde os dois mexeram na mesma coisa.
 */
export function juntaPapel(meu: NoPapel, antes: NoPapel, la: NoPapel): { f: NoPapel; troca: (keyof NoPapel)[] } {
  const f = { ...meu }, troca: (keyof NoPapel)[] = [];
  for (const k of ['tipo', 'nome', 'numero', 'onde', 'vence_em'] as const) {
    if ((meu[k] || null) === (antes[k] || null)) Object.assign(f, { [k]: la[k] });
    else if ((la[k] || null) !== (antes[k] || null) && (la[k] || null) !== (meu[k] || null)) troca.push(k);
  }
  return { f, troca };
}
export interface Papeis { itens: Papel[]; tipos: TipoPapel[]; ajuda: { tipo: TipoPapel; texto: string; norma: Norma; onde: string; meses?: number }[] }
export type SituacaoPacote = 'pronto' | 'esperando' | 'usado' | 'vencido' | 'recolhido';
export interface Pacote {
  id: Id; codigo: string; o_que: string; vence_em: Dia; ciclo_id: Id; situacao: SituacaoPacote; recolhido: { quando: Instante; motivo: string } | null;
  usado: { id: Id; quando: Instante; por: Gente; atendimento_id: Id | null; paciente_id: Id | null; paciente: (Gente & { oculto?: undefined }) | { oculto: true } } | null; versao: number;
}
export type PacoteInteiro = Pacote & { lote: number; metodo: string; esterilizado_em: Instante };
export interface Lote {
  id: Id; numero: number; aparelho_id: Id; aparelho: string; quando: Instante; por: Gente; metodo: string; implante: boolean;
  indicador: { quimico: 'passou' | 'falhou' | null; biologico: 'incubando' | 'negativo' | 'positivo' | null }; situacao: 'esperando' | 'liberado' | 'reprovado';
  liberado: { por: Gente; quando: Instante } | null; reprovado: { por: Gente; quando: Instante; motivo: string } | null;
  conta: Record<'total' | SituacaoPacote, number>; pacotes?: Pacote[]; versao: number;
}
export interface Lotes { itens: Lote[]; cursor: Id | null; antes: { o_que: string; dias: number; quantos: number }[]; metodos: string[] }
export type TipoItem = 'leitura' | 'extremos' | 'ocorrencia' | 'lote' | 'papel' | 'aparelho' | 'roteiro' | 'pacotes';
export interface ItemHoje { tipo: TipoItem; urgencia: 'agora' | 'atrasado' | 'hoje' | 'logo'; titulo: string; porque: string; id: Id | null; turno?: Turno; onde?: string | null }
export interface Hoje { dia: Dia; turno: Turno; itens: ItemHoje[]; leituras: { feitas: number; pedidas: number }; perdidas: { id: Id; nome: string; turno: Turno }[] }

/** Cria com id nosso: se a rede cair no meio, o pedido vai de novo e grava um só. */
export const cria = <T>(caminho: string, corpo: object): Promise<T> => pede<T>('POST', caminho, { id: uuid7(), ...corpo }, { repete: true });
/** Muda ou anda uma coisa que tem `versao`. */
export const muda = <T>(caminho: string, corpo: object): Promise<T> => pede<T>('PATCH', caminho, corpo, { repete: true });
export const anda = <T>(caminho: string, corpo: object): Promise<T> => pede<T>('POST', caminho, corpo, { repete: true });
export const abreLote = (id: Id): Promise<Lote> => le<Lote>(`/ciclos/${id}`);

export const TURNO: Record<Turno, string> = { manha: 'manhã', tarde: 'tarde', noite: 'noite' };
export const TURNOS: Turno[] = ['manha', 'tarde', 'noite'];
export const TIPO: Record<TipoAparelho, string> = { geladeira_vacina: 'Geladeira de vacina', geladeira_medicamento: 'Geladeira de medicamento', freezer: 'Freezer', ambiente: 'Ambiente', autoclave: 'Autoclave', outro: 'Outro' };
export const TIPO_PAPEL: Record<TipoPapel, string> = { alvara: 'Alvará', licenca: 'Licença sanitária', conselho: 'Registro no conselho', cnes: 'CNES', seguro: 'Seguro', certificado: 'Certificado digital', contrato: 'Contrato', manutencao: 'Manutenção', pragas: 'Controle de pragas', agua: "Caixa d'água", residuos: 'Plano de resíduos', treinamento: 'Treinamento', outro: 'Outro' };

/** `5.2` vira `5,2`, e o negativo leva o sinal de menos de verdade. */
export const grau = (v: number): string => String(v).replace('.', ',').replace('-', '\u2212');

/** O que o teclado já escreveu. Vazio é sem número; `-` sozinho ainda não é número. */
export function tecla(t: string, k: string): string {
  if (k === 'apaga') return t.slice(0, -1);
  if (k === '-') return t.startsWith('-') ? t.slice(1) : `-${t}`;
  if (k === ',') return t.includes(',') ? t : `${/\d/.test(t) ? t : `${t}0`},`;
  if (!/^\d$/.test(k)) return t;
  const [inteiro = '', casa] = t.replace('-', '').split(',');
  // O termômetro mostra uma casa. Outra tecla ali é dedo a mais, e não troca o que já está certo.
  if (casa !== undefined) return casa ? t : t + k;
  if (inteiro.length >= 3) return t;
  return inteiro === '0' ? `${t.slice(0, -1)}${k}` : t + k;
}
export function numero(t: string): number | null {
  const v = Number(t.replace(',', '.'));
  return /\d/.test(t) && Number.isFinite(v) ? v : null;
}
/** Digitou 52 numa geladeira de 2 a 8: quase sempre faltou a vírgula. A tela pergunta, e não troca sozinha. */
export function faltouVirgula(t: string, f: Faixa | null): string | null {
  const v = numero(t);
  if (v === null || !f || t.includes(',') || Math.abs(v) < 10) return null;
  const folga = f.ate - f.de;
  const longe = v > f.ate + folga || v < f.de - folga;
  const certo = v / 10;
  return longe && certo >= f.de - folga && certo <= f.ate + folga ? `${t.slice(0, -1)},${t.slice(-1)}` : null;
}
export const fora = (v: number, f: Faixa | null): boolean => f !== null && (v < f.de || v > f.ate);
/** A régua: a faixa no meio, com folga dos lados, e a ponta que anda se o valor sair dela. */
export function regua(f: Faixa, v: number | null = null): { lo: number; hi: number; x: (n: number) => number } {
  const folga = (f.ate - f.de) * 0.6;
  const lo = Math.min(f.de - folga, v ?? Infinity);
  const hi = Math.max(f.ate + folga, v ?? -Infinity);
  const borda = (hi - lo) * 0.04;
  return { lo, hi, x: (n) => Math.max(0, Math.min(100, ((n - lo + borda) / (hi - lo + borda * 2)) * 100)) };
}
/** Os que faltam ler neste turno, a partir de um deles, na ordem da lista: quem está na ronda anda em linha. */
export function ronda(l: Aparelho[], turno: Turno, primeiro?: Id): Aparelho[] {
  const v = l.filter((a) => a.ativo && a.hoje.some((h) => h.turno === turno && h.falta));
  const i = v.findIndex((a) => a.id === primeiro);
  if (i > 0) return [...v.slice(i), ...v.slice(0, i)];
  const este = i < 0 ? l.find((a) => a.id === primeiro) : undefined;
  return este ? [este, ...v] : v;
}
export const ultimaDe = (a: Aparelho): Leitura | null => a.hoje.reduce<Leitura | null>((u, h) => (h.leitura && (!u || h.leitura.quando > u.quando) ? h.leitura : u), null);
/** Máxima e mínima de hoje já escritas. Na geladeira de vacina, a norma pede as duas todo dia. */
export const temExtremos = (a: Aparelho): boolean => a.hoje.some((h) => h.leitura?.minima != null && h.leitura.maxima != null);
/** De quanto em quanto tempo, como a pessoa fala. */
export const cada = (n: number): string => ({ 1: 'Todo dia', 7: 'Toda semana', 30: 'Todo mês', 180: 'A cada seis meses' })[n] ?? `A cada ${n} dias`;
export function prazo(faltam: number): string {
  if (faltam < -1) return `Venceu há ${-faltam} dias`;
  return faltam === -1 ? 'Venceu ontem' : faltam === 0 ? 'Vence hoje' : faltam === 1 ? 'Vence amanhã' : `Vence em ${faltam} dias`;
}
