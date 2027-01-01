import { plural } from '../nucleo/texto';
import type { Id, Instante } from '../nucleo/tipos';

export type TipoPlanilha = 'pacientes' | 'agenda' | 'procedimentos';
export type Passo = 'lida' | 'conferindo' | 'conferida' | 'entrando' | 'pronta' | 'desfazendo' | 'desfeita';
export type SituacaoLinha = 'nova' | 'repete' | 'erro' | 'entrou' | 'voltou' | 'ficou';
export interface Resumo { id: Id; tipo: TipoPlanilha; arquivo: string; situacao: Passo; total: number; andou: number; criada_por: string; criada_em: Instante; confirmada_em: Instante | null; desfeita_em: Instante | null; versao: number }
export interface Coluna { nome: string; campo: string | null; exemplos: string[] }
export interface Importacao extends Resumo {
  colunas: Coluna[];
  campos: { id: string; nome: string; obrigatorio: boolean }[];
  faltam: string[];
  contas: Partial<Record<SituacaoLinha | 'com_aviso' | 'mesmo_nome', number>>;
}
export interface Linha { linha: number; situacao: SituacaoLinha; porque: string | null; alvo_id: Id | null; nome: string | null; celulas: string[] | null }

export const PLANILHAS: { v: TipoPlanilha; t: string; d: string }[] = [
  { v: 'pacientes', t: 'Pacientes', d: 'Nome, telefone, CPF, convênio e endereço. Comece por aqui.' },
  { v: 'agenda', t: 'Agenda', d: 'Dia, hora, paciente e quem atende. Precisa dos pacientes já aqui.' },
  { v: 'procedimentos', t: 'Serviços', d: 'O nome e o preço do que é cobrado à parte, para os orçamentos.' },
];
const NOMES: Record<TipoPlanilha, [string, string]> = { pacientes: ['paciente', 'pacientes'], agenda: ['horário', 'horários'], procedimentos: ['procedimento', 'procedimentos'] };
export const quantos = (n: number, t: TipoPlanilha): string => plural(n, ...NOMES[t]);
export const andando = (p: Passo): boolean => p.endsWith('ndo');

/** As partes da barra, na ordem em que a pessoa precisa olhar. */
export const PARTES: Record<SituacaoLinha, { um: string; t: string; tom: 'feito' | 'atencao' | 'critico' | 'neutro' }> = {
  nova: { um: 'vai entrar', t: 'vão entrar', tom: 'feito' },
  entrou: { um: 'entrou', t: 'entraram', tom: 'feito' },
  ficou: { um: 'ficou, já em uso', t: 'ficaram, já em uso', tom: 'atencao' },
  repete: { um: 'já estava aqui', t: 'já estavam aqui', tom: 'neutro' },
  erro: { um: 'com problema', t: 'com problema', tom: 'critico' },
  voltou: { um: 'saiu', t: 'saíram', tom: 'neutro' },
};
export const dizParte = (v: SituacaoLinha, n: number): string => `${n.toLocaleString('pt-BR')} ${n === 1 ? PARTES[v].um : PARTES[v].t}`;
/** Dito antes de confirmar: o dado que não serve não segura a linha, mas também não entra calado. */
export const dizParaConferir = (n: number): string => (n === 1 ? '1 linha tem um dado para conferir. Ela entra, e o motivo está ao lado do nome.' : `${n.toLocaleString('pt-BR')} linhas têm um dado para conferir. Elas entram, e o motivo está ao lado de cada nome.`);
/** No fim, o que não entrou: dito em uma frase, com o arquivo só dessas linhas ao lado. */
export function dizFora(i: Importacao): string {
  const [erro, repete] = [i.contas.erro ?? 0, i.contas.repete ?? 0];
  const l = [erro && `${plural(erro, 'com problema', 'com problema')}`, repete && plural(repete, 'que já estava aqui', 'que já estavam aqui')].filter(Boolean);
  return l.length ? `${erro + repete === 1 ? 'Ficou de fora 1 linha' : `Ficaram de fora ${(erro + repete).toLocaleString('pt-BR')} linhas`}: ${l.join(' e ')}.` : '';
}
/** As respostas de quem tem o nome de uma ficha que já existe: a geral, e as exceções ditas linha por linha. */
export interface Resposta { todas: boolean | null; uma: Record<number, boolean> }
export const eOutra = (r: Resposta, linha: number): boolean | null => r.uma[linha] ?? r.todas;
export const respondeu = (r: Resposta, quantas: number): boolean => r.todas !== null || Object.keys(r.uma).length >= quantas;
/** Quantas já foram ditas a mesma pessoa: essas não entram de novo. */
export function mesmas(r: Resposta, quantas: number): number {
  const ditas = Object.values(r.uma);
  const sim = ditas.filter((outra) => !outra).length;
  return r.todas === false ? quantas - (ditas.length - sim) : sim;
}
const ORDEM: SituacaoLinha[] = ['nova', 'entrou', 'ficou', 'repete', 'erro', 'voltou'];
export const partes = (i: Importacao): { v: SituacaoLinha; n: number }[] => ORDEM.map((v) => ({ v, n: i.contas[v] ?? 0 })).filter((p) => p.n);

/** Uma frase para cada importação da lista. */
export function dizPasso(r: Resumo): string {
  switch (r.situacao) {
    case 'lida':
    case 'conferida':
      return 'Espera você confirmar';
    case 'conferindo':
      return 'Conferindo';
    case 'entrando':
      return 'Entrando agora';
    case 'pronta':
      return 'Entrou';
    case 'desfazendo':
      return 'Desfazendo';
    case 'desfeita':
      return 'Desfeita';
  }
}
/** Trocar o campo de uma coluna tira da outra: dois donos para o mesmo campo o servidor recusa. */
export const troca = (l: (string | null)[], i: number, campo: string | null): (string | null)[] => l.map((c, j) => (j === i ? campo : campo && c === campo ? null : c));
