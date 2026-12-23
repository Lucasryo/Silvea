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
  contas: Partial<Record<SituacaoLinha | 'com_aviso', number>>;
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
export const PARTES: Record<SituacaoLinha, { t: string; tom: 'feito' | 'atencao' | 'critico' | 'neutro' }> = {
  nova: { t: 'vão entrar', tom: 'feito' },
  entrou: { t: 'entraram', tom: 'feito' },
  ficou: { t: 'ficaram, já em uso', tom: 'atencao' },
  repete: { t: 'já estavam aqui', tom: 'neutro' },
  erro: { t: 'com problema', tom: 'critico' },
  voltou: { t: 'saíram', tom: 'neutro' },
};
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
