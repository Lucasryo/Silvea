import { mesFalado } from '../dinheiro/mes';
import type { Mes } from '../dinheiro/tipos';
import { reais } from '../nucleo/dinheiro';
import { plural } from '../nucleo/texto';
import type { Centavos, Dia, Instante } from '../nucleo/tipos';

export interface Fatia { nome: string; quantos: number; entrou: Centavos; saiu: Centavos }
export interface Falta { id: string; quantos: number; valor: Centavos | null }
export interface Pasta {
  mes: Mes;
  corre: boolean;
  /** O caixa deste mês está fechado: a pasta é a daquela hora. */
  fechado?: { em: Instante; por: string | null } | null;
  entrou: Centavos;
  saiu: Centavos;
  taxas: Centavos;
  sobra: Centavos;
  a_entrar: Centavos;
  a_sair: Centavos;
  formas: Fatia[];
  categorias: Fatia[];
  /** O que entrou no CPF e em cada CNPJ. Vazio quando o mês teve um só. */
  documentos?: Fatia[];
  arquivos: { id: string; nome: string; diz: string; linhas: number }[];
  falta: Falta[];
}

export interface Acerto { t: string; diz: string; href: string; acao: string }
/** O que falta, dito como tarefa, e a tela onde se resolve. O que a tela não conhece não aparece. */
export function acerto(f: Falta, mes: Mes): Acerto | null {
  const n = (um: string, varios: string): string => plural(f.quantos, um, varios);
  const v = f.valor === null ? '' : reais(f.valor);
  const caixa = `/caixa?mes=${mes}`;
  switch (f.id) {
    case 'sem_confirmar_entrada': return { t: n('pagamento venceu sem confirmação', 'pagamentos venceram sem confirmação'), diz: `${v} fora do que entrou`, href: caixa, acao: 'Conferir no caixa' };
    case 'sem_confirmar_saida': return { t: n('conta venceu sem confirmação', 'contas venceram sem confirmação'), diz: `${v} fora do que saiu`, href: caixa, acao: 'Conferir no caixa' };
    case 'nota_recusada': return { t: n('nota recusada pelo governo', 'notas recusadas pelo governo'), diz: `${v} sem nota. Corrija e envie de novo`, href: '/notas', acao: 'Corrigir' };
    case 'nota_na_fila': return { t: n('nota ainda na fila', 'notas ainda na fila'), diz: `${v} esperando a resposta do governo`, href: '/notas', acao: 'Ver a fila' };
    case 'nota_sem_xml': return { t: n('nota sem o arquivo guardado', 'notas sem o arquivo guardado'), diz: 'Vai na lista, mas sem o XML', href: '/notas', acao: 'Ver as notas' };
    case 'repasse_aberto': return { t: n('atendimento com o repasse aberto', 'atendimentos com o repasse aberto'), diz: 'Só repasse fechado vai na pasta', href: `/repasses?mes=${mes}`, acao: 'Fechar o mês' };
    case 'sem_papel': return { t: n('pagamento sem recibo nem nota', 'pagamentos sem recibo nem nota'), diz: `${v} de pacientes. O recibo sai pelo pagamento, no caixa`, href: caixa, acao: 'Ver no caixa' };
    default: return null;
  }
}
/** `so`: a clínica não tem repasse a fazer, e repasse aberto não é pendência. */
export const acertos = (p: Pasta, so = false): Acerto[] => p.falta.filter((f) => !so || f.id !== 'repasse_aberto').flatMap((f) => acerto(f, p.mes) ?? []);

/** Uma linha para o cartão: o mês e o que ele deu. */
export function emUmaLinha(p: Pasta, hoje: Dia): string {
  if (!p.entrou && !p.saiu) return `Nenhum dinheiro confirmado em ${mesFalado(p.mes, hoje)}`;
  return `Entrou ${reais(p.entrou)}, saiu ${reais(p.saiu)} e ${p.sobra < 0 ? `faltou ${reais(-p.sobra)}` : `sobrou ${reais(p.sobra)}`}, já sem as taxas`;
}
/** As maiores de um lado, com o resto junto. A soma é sempre a do mês. */
export function maiores(v: Fatia[], lado: 'entrou' | 'saiu', cabe = 4): { nome: string; valor: Centavos }[] {
  const x = v.map((f) => ({ nome: f.nome, valor: f[lado] })).filter((f) => f.valor).sort((a, b) => b.valor - a.valor);
  if (x.length <= cabe) return x;
  return [...x.slice(0, cabe - 1), { nome: 'Outras', valor: x.slice(cabe - 1).reduce((s, f) => s + f.valor, 0) }];
}
/** O que cada folha diz de tamanho, na palavra dela. */
const COISA: Record<string, [string, string]> = { recibos: ['recibo', 'recibos'], notas: ['nota', 'notas'], repasses: ['pessoa', 'pessoas'], 'em-aberto': ['conta', 'contas'] };
export const quantas = (id: string, n: number): string => plural(n, ...(COISA[id] ?? (['linha', 'linhas'] as [string, string])));
