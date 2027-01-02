import { reais } from '../nucleo/dinheiro';
import { tamanho } from '../nucleo/envio';
import { lista, plural } from '../nucleo/texto';
import type { Centavos, Id, Instante } from '../nucleo/tipos';
import { semResposta, type Coluna, type SituacaoLinha } from './regra';

/** A mudança inteira de um sistema para o outro, do arquivo solto até a prova. */
export type Etapa = 'chegando' | 'lendo' | 'conferindo' | 'conferida' | 'entrando' | 'provando' | 'pronta' | 'desfazendo' | 'desfeita';
export interface Curta { id: Id; fonte: string; situacao: Etapa; criada_por: string; criada_em: Instante; pronta_em: Instante | null; desfeita_em: Instante | null; versao: number }
export interface Arquivo { id: Id; caminho: string; tamanho: number; situacao: 'chegando' | 'lido' | 'recusado'; porque: string | null; de_id: Id | null; recebido: number }
export type Conta = SituacaoLinha | 'completa' | 'completou' | 'com_aviso';
export interface Parte {
  id: Id;
  tipo: string;
  nome: string;
  arquivo: string;
  folha: string;
  situacao: string;
  total: number;
  andou: number;
  certeza: number;
  colunas: Coluna[];
  /** O que estava escrito acima do cabeçalho. */
  acima?: { linhas: number; textos: string[] };
  faltam: string[];
  contas: Partial<Record<Conta, number>> | null;
  sistema: string | null;
  /** Lista de saúde, para quem não abre prontuário: mexe nela sem ler o que está escrito. */
  escondida: boolean;
}
export interface Nome { id: Id; nome: string }
export interface SemDono { nome: string; quantas: number }
export interface Vista { pacientes: { nome: string; entrou: boolean }[]; horarios: { inicio: Instante; fim: Instante; paciente: string; profissional_id: Id | null; tipo: string | null; entrou: boolean }[] }
export interface Mudanca extends Curta {
  contas_arquivos: { total: number; chegando: number; lidos: number; recusados: number; tamanho: number };
  arquivos: Arquivo[];
  partes: Parte[];
  sem_dono: { profissional: SemDono[]; tipo: SemDono[]; /** Nomes que não se provam de gente nem de serviço: só quem vê prontuário lê. */ fechados?: number };
  equipe: Nome[];
  tipos_atendimento: Nome[];
  tipos: { id: string; nome: string; campos: { id: string; nome: string; obrigatorio: boolean }[] }[];
  vista: Vista;
  parecidas: { quantas: number; itens: Parecida[] };
}
/** Uma ficha que pode ser de quem já veio. A resposta é por linha de cada lista. */
export interface Parecida { parte: Id; linha: number; nome: string; porque: string }
export interface Ditas { todas: boolean | null; uma: Record<string, boolean> }
export const chaveDe = (l: Pick<Parecida, 'parte' | 'linha'>): string => `${l.parte}:${l.linha}`;
/** Sem todas as respostas, não segue. As que não cabem na tela pedem a resposta geral. */
export const faltaDizer = (p: Mudanca['parecidas'] | undefined, r: Ditas): boolean => Boolean(p?.quantas) && r.todas === null && (p!.quantas > p!.itens.length || p!.itens.some((l) => r.uma[chaveDe(l)] === undefined));
/** O que vai no `confirmar`: um sim ou não por todas, ou só quem é outra pessoa. */
export function outrasDe(p: Mudanca['parecidas'] | undefined, r: Ditas): { outras?: boolean | { parte: Id; linha: number }[] } {
  if (!p?.quantas) return {};
  if (r.todas !== null && !Object.values(r.uma).some((x) => x !== r.todas)) return { outras: r.todas };
  return { outras: p.itens.filter((l) => r.uma[chaveDe(l)] ?? r.todas).map(({ parte, linha }) => ({ parte, linha })) };
}
/** O que muda a cada lote, de `?andamento=true`. */
export interface Andamento extends Pick<Mudanca, 'id' | 'situacao' | 'versao'> { partes: Pick<Parte, 'id' | 'situacao' | 'total' | 'andou'>[] }
export interface ParteProvada { id: Id; tipo: string; nome: string; arquivo: string; folha: string; veio: number; entrou: number; ja: number; completou: number; fora: number; olhadas: number; certas: number; bate: boolean; motivos: { porque: string; quantas: number }[] | null; valor: Partial<Record<'entrou' | 'repete' | 'completou' | 'erro', Centavos>> | null; no_caixa: Centavos | null }
export interface Prova { fonte: string; situacao: Etapa; pronta_em: Instante | null; partes: ParteProvada[]; recusados: { caminho: string; porque: string }[]; quantos_recusados: number; amostra: { quantas: number; certas: number; erradas: number } }
export interface Sorteada {
  n: number;
  nome: string;
  paciente_id: Id | null;
  linhas: { coluna: string; antes: string; campo: string | null; depois: string; onde: 'campo' | 'anotacao' | 'evolucao'; igual: boolean }[];
  numeros: Record<string, number>;
  agora: Record<string, number>;
  resposta: 'certo' | 'errado' | null;
  nota: string | null;
}

const LISTAS: Record<string, [string, string]> = {
  procedimentos: ['serviço', 'serviços'],
  pacientes: ['paciente', 'pacientes'],
  complemento: ['linha de cadastro', 'linhas de cadastro'],
  indice: ['nome de arquivo', 'nomes de arquivo'],
  alergias: ['alergia', 'alergias'],
  remedios: ['remédio', 'remédios'],
  evolucoes: ['evolução', 'evoluções'],
  anotacoes: ['registro', 'registros'],
  agenda: ['horário', 'horários'],
  financeiro: ['conta', 'contas'],
  arquivos: ['foto ou PDF', 'fotos e PDF'],
};
export const mil = (n: number): string => n.toLocaleString('pt-BR');
export function quantas(n: number, tipo: string): string {
  const [um, varios] = LISTAS[tipo] ?? ['linha', 'linhas'];
  return `${mil(n)} ${n === 1 ? um : varios}`;
}
/** `Vai entrar 1 paciente`, `Vão entrar 1 paciente e 2 exames`. O verbo segue a conta. */
export const entram = (vem: string[]): string => `${vem.length === 1 && vem[0]!.startsWith('1 ') ? 'Vai' : 'Vão'} entrar ${lista(vem)}.`;
export const trabalhando = (e: Etapa): boolean => e.endsWith('ndo') && e !== 'chegando';
/** Põe o andamento no que já está na tela. Nulo quando mudou algo além da conta: aí é preciso buscar tudo de novo. */
export function comAndamento(m: Mudanca, a: Andamento): Mudanca | null {
  const deLa = new Map(a.partes.map((p) => [p.id, p]));
  if (a.id !== m.id || a.versao !== m.versao || a.situacao !== m.situacao || deLa.size !== m.partes.length || m.partes.some((p) => deLa.get(p.id)?.situacao !== p.situacao)) return null;
  return { ...m, partes: m.partes.map((p) => ({ ...p, ...deLa.get(p.id) })) };
}
export const conta = (p: Parte, ...quais: Conta[]): number => quais.reduce((s, q) => s + (p.contas?.[q] ?? 0), 0);
export const vaoEntrar = (p: Parte): number => conta(p, 'nova', 'completa');

/** A frase de cada lista, na língua de quem olha: "isto parece a lista de pacientes". */
export function parece(p: Parte): string {
  if (p.folha === 'agenda') return 'Quem só estava na agenda, com nome completo e telefone, ganha ficha';
  if (p.tipo === 'fora') return 'Não reconheci esta lista';
  if (p.sistema) return `Formato do ${p.sistema}`;
  return p.certeza >= 85 ? 'Tenho certeza' : p.certeza >= 60 ? 'Parece ser isto' : 'Confira se é isto mesmo';
}
/** Quantas colunas desta lista ninguém reconheceu e esperam resposta. */
export const caladas = (p: Pick<Parte, 'colunas'>): number => semResposta(p.colunas, p.colunas.map((c) => c.campo)).length;
const dizCaladas = (n: number): string => (n === 1 ? 'Há uma coluna que não reconheci' : `Há ${n} colunas que não reconheci`);
/** O que ainda pede a pessoa. Sem nada aqui, é só trazer. */
export type Duvida = { q: 'parte'; p: Parte; diz: string } | { q: 'profissional' | 'tipo'; n: SemDono };
export function duvidas(m: Mudanca): Duvida[] {
  return [
    ...m.partes.filter((p) => p.tipo !== 'arquivos' && p.folha !== 'agenda' && (p.tipo === 'fora' || p.faltam.length || p.certeza < 60 || caladas(p))).map((p) => ({ q: 'parte' as const, p, diz: p.tipo === 'fora' ? 'O que é esta lista?' : p.faltam.length ? `Não achei ${p.faltam.map((f) => f.toLowerCase()).join(', ')}` : p.certeza < 60 ? `É mesmo ${p.nome.toLowerCase()}?` : dizCaladas(caladas(p)) })),
    ...m.sem_dono.profissional.map((n) => ({ q: 'profissional' as const, n })),
    ...m.sem_dono.tipo.map((n) => ({ q: 'tipo' as const, n })),
  ];
}
/** Quanto desta lista já foi no passo de agora, de 0 a 1. A que espera a vez traz a conta do passo de antes: vale zero. */
export function foi(m: { situacao: Etapa }, p: Parte): number {
  const espera: Partial<Record<Etapa, string>> = { conferindo: 'lida', entrando: 'conferida', desfazendo: 'pronta' };
  if (m.situacao === 'provando') return 1;
  return !p.total || p.situacao === espera[m.situacao] ? 0 : Math.min(1, p.andou / p.total);
}
/** Quanto do trabalho de agora já foi, de 0 a 1. A gota enche até aqui. */
export function nivel(m: Mudanca, subiu: number | null): number {
  if (m.situacao === 'chegando') return subiu ?? 0;
  if (m.situacao === 'conferida' || m.situacao === 'pronta') return 1;
  const total = m.partes.reduce((s, p) => s + p.total, 0);
  return total ? m.partes.reduce((s, p) => s + foi(m, p) * p.total, 0) / total : 0.04;
}
/** A soma do que vai entrar, em palavras: "1.204 pacientes, 8.310 evoluções e 12 horários". */
export function resumo(partes: { tipo: string; n: number }[]): string[] {
  const m = new Map<string, number>();
  for (const p of partes) if (p.n && LISTAS[p.tipo] && p.tipo !== 'indice') m.set(p.tipo, (m.get(p.tipo) ?? 0) + p.n);
  return [...m].map(([t, n]) => quantas(n, t));
}
export const nomeDoArquivo = (c: string): string => c.split('/').at(-1) ?? c;

/** A frase curta que a prova dá para cada lista. */
export function dizProva(p: ParteProvada): string {
  const l = [p.entrou && `${mil(p.entrou)} ${p.entrou === 1 ? 'entrou' : 'entraram'}`, p.ja && `${mil(p.ja)} já ${p.ja === 1 ? 'estava' : 'estavam'} aqui`, p.completou && `${mil(p.completou)} ${p.completou === 1 ? 'completou uma ficha' : 'completaram fichas'}`, p.fora && `${mil(p.fora)} ${p.fora === 1 ? 'ficou' : 'ficaram'} de fora`];
  return l.filter(Boolean).join(', ') || 'Nada novo';
}
export function dizValores(p: ParteProvada): string {
  if (!p.valor || !Object.keys(p.valor).length || !['financeiro', 'arquivos'].includes(p.tipo)) return '';
  const v = p.valor;
  const veio = (v.entrou ?? 0) + (v.repete ?? 0) + (v.completou ?? 0) + (v.erro ?? 0);
  // Nos arquivos a conta é de tamanho: cada um foi lido inteiro de novo.
  if (p.tipo === 'arquivos') return !v.entrou ? '' : `${tamanho(v.entrou ?? 0)} de ${tamanho(veio)}, lidos de novo do começo ao fim.`;
  const ja = (v.repete ?? 0) + (v.completou ?? 0);
  return [`Vieram ${reais(veio)}.`, v.entrou && `Entraram ${reais(v.entrou)}, e o caixa soma ${reais(p.no_caixa ?? 0)}.`, ja && `Já estavam aqui ${reais(ja)}.`, v.erro && `Ficaram de fora ${reais(v.erro)}.`].filter(Boolean).join(' ');
}
/** Tudo que entrou foi aberto de novo e estava igual. */
export const fechou = (p: Prova): boolean => p.partes.every((x) => x.bate);
export const dizFalta = (n: number): string => (n ? plural(n, 'linha vai ficar de fora', 'linhas vão ficar de fora') : 'Nada fica de fora');

/**
 * Como pedir ou exportar, só com o que cada um publica na própria ajuda. Onde não há instrução pública, o caminho é a
 * carta. Conferido em dezembro de 2026.
 */
export interface Guia { nome: string; passos: string[]; dica?: string }
export const GUIAS: Guia[] = [
  { nome: 'iClinic', passos: ['Entre com o usuário administrador.', 'Abra Configurações da Conta e escolha Exportar dados.', 'O link chega por e-mail. Baixe e solte aqui o que vier.'], dica: 'Segundo a ajuda deles, dá para pedir até 60 dias depois do fim do contrato.' },
  { nome: 'Simples Dental', passos: ['Toque na engrenagem e abra Exportação.', 'Escolha receber por e-mail. Vem uma planilha do Excel.', 'Fotos e documentos: peça a cópia completa ao suporte.'] },
  { nome: 'Prontuário Verde', passos: ['Peça a exportação dos dados na central de ajuda deles.', 'Vem um ZIP com planilhas e uma pasta de documentos.', 'Solte o ZIP inteiro. Este formato eu conheço de cor.'] },
  { nome: 'vSaúde', passos: ['Peça a cópia dos dados no próprio sistema.', 'Ela chega por e-mail em até um dia, em arquivos CSV.', 'Baixe logo: o link deles vale 7 dias.'] },
  { nome: 'Feegow', passos: ['Abra a central de relatórios e exporte pacientes, agenda e financeiro em Excel.', 'Peça ao suporte os prontuários e os arquivos.', 'Junte tudo e solte de uma vez.'] },
  { nome: 'MedLite', passos: ['Peça ao suporte a exportação completa.', 'Vem um ZIP com um arquivo por paciente.', 'Solte o ZIP inteiro.'] },
  { nome: 'Google Agenda', passos: ['No computador, abra Configurações e depois Importar e exportar.', 'Toque em Exportar. Vem um ZIP com uma agenda em cada arquivo.', 'Solte o ZIP aqui.'] },
];
export const OUTRO: Guia = { nome: 'Outro sistema', passos: ['Procure Exportar, Relatórios ou Backup nas configurações.', 'Prefira Excel, CSV, JSON ou XML, com o código do paciente.', 'Não achou? Mande a carta ao fornecedor. Ela já sai pronta, no papel da clínica.'] };
export const guiaDe = (fonte: string): Guia => {
  const f = fonte.trim().toLowerCase();
  return GUIAS.find((g) => g.nome.toLowerCase() === f) ?? OUTRO;
};
