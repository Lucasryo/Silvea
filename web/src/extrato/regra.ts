/** O extrato contado como história: o que cada linha é, a pergunta de cada dúvida e a frase de cada mês. */
import type { Mes } from '../dinheiro/tipos';
import { mesFalado, nomeMes, somaMes } from '../dinheiro/mes';
import { reais } from '../nucleo/dinheiro';
import { alta, diaCurto } from '../nucleo/tempo';
import { plural } from '../nucleo/texto';
import type { Centavos, Dia, Id } from '../nucleo/tipos';

export interface Fatia { categoria: string | null; entrou: boolean; valor: Centavos; quantas: number }
export interface Alguem { grupo: string; quem: string; valor: Centavos; quantas: number }
export interface Prontas { quantas: number; entrou: Centavos; saiu: Centavos; novas: number; pagam: number; ja: number }
export interface DoMes {
  mes: Mes;
  entrou: Centavos;
  saiu: Centavos;
  andou: Centavos;
  linhas: number;
  fechadas: number;
  sem_nome: Centavos;
  quantas_sem_nome: number;
  prontas: Prontas;
  fatias: Fatia[];
  de_quem: Alguem[];
  para_quem: Alguem[];
}
export interface LinhaCurta { id: Id; dia: Dia; valor: Centavos; quem: string; texto: string }
export interface Conta { id: Id; descricao: string; nome: string | null; vence_em: Dia; versao: number; valor: Centavos }
export interface Pergunta {
  tipo: 'conta' | 'palpite' | 'aberta';
  chave: string;
  entrou: boolean;
  quem: string;
  categoria: string | null;
  porque: string | null;
  quantas: number;
  meses: number;
  soma: Centavos;
  linhas: LinhaCurta[];
  opcoes: Conta[];
}
export interface Repete { grupo: string; nome: string; categoria: string | null; dia: number; valor: Centavos; igual: boolean; meses: number; proxima: Dia; repete: boolean | null }
export interface ContaNossa { id: Id; nome: string; cartao: boolean; linhas: number; saldo: Centavos | null; saldo_em: Dia | null; ate: Dia; faltam: { de: Dia; ate: Dia }[] }
export interface Previsao { saldo: Centavos; entra: Centavos; costuma: Centavos | null; a_entrar: Centavos; a_sair: Centavos; sobra: Centavos; vencem: { nome: string; dia: Dia; valor: Centavos; no_caixa: boolean }[] }
export interface Extrato {
  hoje: Dia;
  contas: ContaNossa[];
  meses: DoMes[];
  perguntas: { quantas: number; itens: Pergunta[] };
  repetem: Repete[];
  previsao: Previsao | null;
  maquininha: boolean;
}

/** Gente que mandou dinheiro e não está no cadastro: uma pergunta só, para todas. */
export const GENTE = '+*';

interface Categoria { v: string; t: string; /** Na pergunta: "É aluguel?" */ p: string }
const c = (v: string, t: string, p = t.toLowerCase()): Categoria => ({ v, t, p });
/** Na ordem em que se escolhe com os números do teclado. */
export const ENTRA: Categoria[] = [
  c('atendimentos', 'Atendimento'), c('convenios', 'Convênio', 'pagamento de convênio'), c('orcamentos', 'Orçamento', 'pagamento de orçamento'), c('cartao', 'Cartão', 'depósito da maquininha'),
  c('transferencia', 'Entre as minhas contas', 'dinheiro entre as suas contas'), c('rendimentos', 'Rendimento'), c('devolucoes', 'Devolução'), c('emprestimos', 'Empréstimo'), c('outros', 'Outra coisa'),
];
export const SAI: Categoria[] = [
  c('equipe', 'Equipe', 'pagamento da equipe'), c('aluguel', 'Aluguel'), c('contas_da_casa', 'Luz, água e internet', 'conta de luz, água ou internet'), c('material', 'Material'), c('impostos', 'Imposto'),
  c('sistemas', 'Sistema ou assinatura', 'sistema ou assinatura'), c('servicos', 'Serviço', 'um serviço contratado'), c('retiradas', 'Retirada dos sócios', 'retirada dos sócios'), c('transferencia', 'Entre as minhas contas', 'dinheiro entre as suas contas'),
  c('marketing', 'Divulgação'), c('tarifas', 'Tarifa'), c('emprestimos', 'Empréstimo'), c('fatura', 'Fatura do cartão'), c('repasses', 'Repasse'), c('devolucoes', 'Devolução'), c('outros', 'Outra coisa'),
];
export const lado = (entrou: boolean): Categoria[] => (entrou ? ENTRA : SAI);
const NOMES: Record<string, string> = { atendimentos: 'Atendimentos', convenios: 'Convênios', orcamentos: 'Orçamentos', cartao: 'Cartão', rendimentos: 'Rendimentos', devolucoes: 'Devoluções', emprestimos: 'Empréstimos', transferencia: 'Entre contas', outros: 'Outros', impostos: 'Impostos', sistemas: 'Sistemas', servicos: 'Serviços', retiradas: 'Sócios', tarifas: 'Tarifas', fatura: 'Fatura do cartão', repasses: 'Repasses' };
export const nomeDe = (v: string | null): string => (v === null ? 'Ainda sem nome' : (NOMES[v] ?? SAI.find((x) => x.v === v)?.t ?? alta(v.replaceAll('_', ' '))));

/** Os treze meses até hoje, com buraco onde não há extrato: o desenho não encolhe nem estica. */
export function coluna(meses: DoMes[], hoje: Mes, n = 13): { mes: Mes; m: DoMes | null }[] {
  const por = new Map(meses.map((m) => [m.mes, m]));
  return Array.from({ length: n }, (_, i) => {
    const mes = somaMes(hoje, i - n + 1);
    return { mes, m: por.get(mes) ?? null };
  });
}
/** Altura de 0 a 1, com um fio para o que é pequeno e não é zero. */
export const alto = (v: Centavos, teto: Centavos): number => (v ? Math.max(0.02, v / Math.max(1, teto)) : 0);
export const teto = (meses: DoMes[]): Centavos => Math.max(1, ...meses.flatMap((m) => [m.entrou, m.saiu]));

/** O mês que a tela abre: o de agora, se já tem linha, ou o último que tem. */
export const abre = (meses: DoMes[], pedido: string | null): Mes | null => (meses.some((m) => m.mes === pedido) ? pedido : (meses.at(-1)?.mes ?? null));

export function manchete(m: DoMes, hoje: Dia): string {
  const nome = alta(mesFalado(m.mes, hoje));
  const sobra = m.entrou - m.saiu;
  const agora = m.mes === hoje.slice(0, 7);
  if (!m.entrou && !m.saiu) return `${nome} só teve dinheiro entre contas`;
  if (agora) return sobra >= 0 ? `${nome} tem ${reais(sobra)} de sobra até aqui` : `${nome} está ${reais(-sobra)} no vermelho até aqui`;
  return sobra >= 0 ? `${nome} deixou ${reais(sobra)}` : `${nome} fechou ${reais(-sobra)} no vermelho`;
}
/** Quanto a categoria mudou do mês anterior, só quando a diferença merece atenção e o mês já acabou. */
export function mudou(f: Fatia, antes: DoMes | null | undefined, agora: boolean): { diz: string; pesa: boolean } | null {
  if (!antes || agora || f.categoria === null) return null;
  const era = antes.fatias.find((x) => x.categoria === f.categoria && x.entrou === f.entrou)?.valor ?? 0;
  const dif = f.valor - era;
  if (!era || Math.abs(dif) < 5_000 || Math.abs(dif) * 10 < era) return null;
  // Gasto que cresceu mais de um quarto é o que a pessoa quer ver primeiro.
  return { diz: `${reais(Math.abs(dif))} ${dif > 0 ? 'a mais' : 'a menos'} que ${nomeMes(antes.mes)}`, pesa: !f.entrou && dif * 4 > era };
}
/** Quanto do dinheiro do mês já tem explicação, de 0 a 1. */
export const explicado = (m: DoMes): number => (m.entrou + m.saiu ? 1 - m.sem_nome / (m.entrou + m.saiu) : 1);

export function pergunta(p: Pergunta): string {
  if (p.tipo === 'conta') {
    const o = p.opcoes[0]!;
    if (p.opcoes.length > 1) return 'Qual destas contas ele paga?';
    return p.entrou ? `É ${o.nome ? `de ${o.nome}` : 'esta conta'}, ${o.descricao}?` : `É ${o.descricao}?`;
  }
  if (p.chave === GENTE) return p.quantas === 1 ? 'É um atendimento?' : 'É tudo atendimento?';
  if (p.tipo === 'palpite') return `É ${lado(p.entrou).find((x) => x.v === p.categoria)?.p ?? 'isto'}?`;
  return 'O que é isto?';
}
/** De quem é, na linha grande do cartão. */
export const deQuem = (p: Pergunta): string => (p.chave === GENTE && p.quantas > 1 ? `${p.quantas} pagamentos de quem não está no cadastro` : p.quem);
export function vezes(p: Pergunta): string {
  if (p.quantas === 1) return alta(diaCurto(p.linhas[0]!.dia));
  return p.meses > 1 ? `${p.quantas} vezes, em ${p.meses} meses` : `${p.quantas} vezes no mesmo mês`;
}

export function oQueVai(p: Prontas): string {
  const v = [p.novas && plural(p.novas, 'lançamento novo', 'lançamentos novos'), p.pagam && plural(p.pagam, 'conta paga', 'contas pagas'), p.ja && `${p.ja} que ${p.ja === 1 ? 'já estava' : 'já estavam'} no caixa ou só ${p.ja === 1 ? 'mudou' : 'mudaram'} de conta`].filter(Boolean) as string[];
  return v.length > 1 ? `${v.slice(0, -1).join(', ')} e ${v.at(-1)}` : (v[0] ?? '');
}
export const somaProntas = (meses: DoMes[]): Prontas =>
  meses.reduce<Prontas>((t, { prontas: p }) => ({ quantas: t.quantas + p.quantas, entrou: t.entrou + p.entrou, saiu: t.saiu + p.saiu, novas: t.novas + p.novas, pagam: t.pagam + p.pagam, ja: t.ja + p.ja }), { quantas: 0, entrou: 0, saiu: 0, novas: 0, pagam: 0, ja: 0 });

export interface Chegou { conta_id: Id | null; conta: string | null; nova: boolean; linhas: number; novas: number; de: Dia; ate: Dia }
export interface Entregue { tipo: 'extrato' | 'maquininha' | 'repetido'; chegou: Chegou[] }
export function oQueChegou(r: Entregue): string {
  const x = r.chegou[0];
  if (!x) return 'Este arquivo já tinha chegado.';
  const [um, dois] = r.tipo === 'maquininha' ? ['venda', 'vendas'] : ['linha', 'linhas'];
  const novas = r.chegou.reduce((t, y) => t + y.novas, 0);
  const linhas = r.chegou.reduce((t, y) => t + y.linhas, 0);
  const onde = r.chegou.map((y) => y.conta).filter(Boolean).join(' e ');
  const quando = x.de === x.ate ? diaCurto(x.de) : `${diaCurto(x.de)} a ${diaCurto(x.ate)}`;
  const quanto = !novas ? 'Já estava tudo aqui' : novas === linhas ? plural(novas, um!, dois!) : `${plural(novas, `${um} nova`, `${dois} novas`)}, ${linhas - novas} já ${linhas - novas === 1 ? 'estava' : 'estavam'} aqui`;
  return [onde, quanto, quando].filter(Boolean).join('. ');
}
