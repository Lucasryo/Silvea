import { lista, plural } from '../nucleo/texto';
import type { Id, Instante } from '../nucleo/tipos';

export type TipoPlanilha = 'pacientes' | 'agenda' | 'procedimentos';
export type Passo = 'lida' | 'conferindo' | 'conferida' | 'entrando' | 'pronta' | 'desfazendo' | 'desfeita';
export type SituacaoLinha = 'nova' | 'completa' | 'completou' | 'repete' | 'erro' | 'entrou' | 'voltou' | 'ficou';
export interface Resumo { id: Id; tipo: TipoPlanilha; arquivo: string; situacao: Passo; total: number; andou: number; criada_por: string; criada_em: Instante; confirmada_em: Instante | null; desfeita_em: Instante | null; versao: number }
export type Cuidado = 'alergia' | 'remedio' | 'convenio';
export interface Coluna { nome: string; campo: string | null; exemplos: string[]; /** Parece falar de saúde ou de convênio, e não virou campo: a tela diz para onde vai. */ cuidado?: Cuidado }
export interface Aba { nome: string; linhas: number; fora: string | null }
/** Coluna que a pessoa disse para não trazer. Nulo é coluna sem campo: vai para a ficha como estava. */
export const FORA = 'fora';
export interface Importacao extends Resumo {
  colunas: Coluna[];
  /** As abas da planilha, quando há mais de uma: quantas linhas cada uma deu, ou por que ficou. */
  abas?: Aba[];
  campos: { id: string; nome: string; obrigatorio: boolean }[];
  faltam: string[];
  /** Quantas pessoas trazem alergia, para conferir na ficha. */
  com_alergia?: number;
  contas: Partial<Record<SituacaoLinha | 'com_aviso' | 'mesmo_nome', number>>;
}
export interface Linha { linha: number; /** "linha 5", ou "linha 5 da aba Alergias". */ onde?: string; situacao: SituacaoLinha; porque: string | null; alvo_id: Id | null; nome: string | null; celulas: string[] | null }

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
  completa: { um: 'completa uma ficha daqui', t: 'completam fichas daqui', tom: 'feito' },
  completou: { um: 'completou uma ficha', t: 'completaram fichas', tom: 'feito' },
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
const ORDEM: SituacaoLinha[] = ['nova', 'completa', 'entrou', 'completou', 'ficou', 'repete', 'erro', 'voltou'];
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
/** Na planilha de pacientes, duas colunas destas viram uma resposta só. */
export const SE_JUNTAM: readonly string[] = ['alergias', 'remedios'];
/** Trocar o campo de uma coluna tira da outra: dois donos para o mesmo campo o servidor recusa, menos nos que se juntam. */
export const troca = (l: (string | null)[], i: number, campo: string | null, juntam: readonly string[] = []): (string | null)[] => l.map((c, j) => (j === i ? campo : campo && c === campo && !juntam.includes(campo) ? null : c));

/** As colunas que a pessoa disse para não trazer. */
export const deFora = (i: Pick<Importacao, 'colunas'>): string[] => i.colunas.filter((c) => c.campo === FORA).map((c) => c.nome);
/** As que não têm campo: entram na ficha com o nome delas, e nada se perde. */
export const naFicha = (i: Pick<Importacao, 'colunas' | 'tipo'>): string[] => (i.tipo === 'pacientes' ? i.colunas.filter((c) => !c.campo).map((c) => c.nome) : []);
/** O que uma coluna vira, na língua de quem olha. */
export const vira = (campo: string | null, campos: Importacao['campos'], tipo: TipoPlanilha): string => campos.find((c) => c.id === campo)?.nome ?? (campo === FORA || tipo !== 'pacientes' ? 'Não vai entrar' : 'Vai para a ficha como está');
/** Uma frase por aba que ficou, com o motivo. */
export const abasFora = (i: Pick<Importacao, 'abas'>): Aba[] => (i.abas ?? []).filter((a) => a.fora);
export function dizAbas(i: Pick<Importacao, 'abas'>): string {
  const lidas = (i.abas ?? []).filter((a) => !a.fora);
  return lidas.length > 1 ? `Li ${lidas.length} abas: ${lista(lidas.map((a) => `${a.nome} (${plural(a.linhas, 'linha', 'linhas')})`))}.` : '';
}
export const dizAlergia = (n: number, entrou: boolean): string => `${n === 1 ? '1 pessoa' : `${n.toLocaleString('pt-BR')} pessoas`} com alergia, ou com algo que pode ser alergia. ${entrou ? 'Está na ficha, e pede para conferir até alguém perguntar à pessoa.' : 'Entra na ficha, e pede para conferir na primeira consulta.'}`;
