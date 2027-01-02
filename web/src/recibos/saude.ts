import type { Centavos, Dia, Id } from '../nucleo/tipos';
import { diaCurto, somaDias } from '../nucleo/tempo';
import { reais } from '../nucleo/dinheiro';
import { plural } from '../nucleo/texto';

/** O que falta lançar no Receita Saúde, o recibo eletrônico da Receita de quem recebe no CPF. A Silvea não lança lá. */
export type Falta = 'cpf_de_quem_pagou' | 'cpf_do_paciente' | 'quem_atendeu';
export interface Lancar {
  lancamento_id: Id;
  profissional_id: Id | null;
  profissional: string | null;
  dia: Dia;
  paciente_id: Id;
  paciente: string;
  paciente_cpf: string | null;
  pagador: string;
  pagador_cpf: string | null;
  outro_paga: boolean;
  o_que: string;
  valor: Centavos;
  marca_id: Id | null;
  lancado: Centavos | null;
  lancado_em: Dia | null;
  /** `mudou`: lançado com um valor, e depois voltou dinheiro. */
  situacao: 'falta' | 'lancado' | 'mudou';
  falta: Falta[];
  ate: Dia;
}
/** Uma página. A conta do total e os arquivos vêm só na primeira. */
export interface Saude { usa: boolean; de: Dia; ate: Dia; itens: Lancar[]; proximo: string | null; falta?: number; lancados?: number; arquivos?: Arquivo[]; /** Contas que vieram pagas de outro sistema. */ vieram_pagos?: { quantos: number; valor: Centavos } }
export interface AvisoSaude { usa: boolean; falta: number; valor: Centavos; mudou: number; ate: Dia | null; do_ano_passado: number }

export const chave = (x: Pick<Lancar, 'lancamento_id' | 'profissional_id'>): string => `${x.lancamento_id}${x.profissional_id ?? ''}`;
/** A frase do botão. Sem nada a fazer, nulo: a tela não diz nada. */
export function avisa(a: AvisoSaude | null): { t: string; diz: string } | null {
  if (!a?.usa || (!a.falta && !a.mudou)) return null;
  if (!a.falta) return { t: `${plural(a.mudou, 'lançamento mudou', 'lançamentos mudaram')} depois do Receita Saúde`, diz: 'Voltou dinheiro. A Receita só cancela em até dez dias: veja o que fazer' };
  const prazo = a.ate ? ` até ${diaCurto(a.ate)}` : '';
  return { t: `Falta lançar ${a.falta} no Receita Saúde`, diz: a.do_ano_passado ? `${a.do_ano_passado === a.falta ? 'Do ano passado' : `${a.do_ano_passado} do ano passado`},${prazo}` : 'A Silvea não lança na Receita. Você lança lá e marca aqui' };
}
/** O que foi devolvido inteiro não se lança de novo: só se cancela lá e se tira a marca aqui. */
export const seMarca = (x: Lancar): boolean => x.situacao !== 'lancado' && x.valor > 0;
/** A Receita só cancela em até dez dias da emissão. Depois disso ela não diz o que fazer, e a Silvea não inventa. */
export const cancelaAte = (x: Lancar): Dia | null => x.lancado_em && somaDias(x.lancado_em, 10);
export function oQueMudou(x: Lancar, hoje: Dia): string {
  const [ate, houve] = [cancelaAte(x), x.valor ? 'O valor mudou depois de lançado' : 'O dinheiro voltou inteiro'];
  if (ate && hoje > ate) return `${houve}, e o prazo da Receita para cancelar foi até ${diaCurto(ate)}, dez dias depois de emitir. Fale com o contador antes de mexer lá`;
  return `${houve}. A Receita cancela em até dez dias da emissão${ate ? `: cancele lá até ${diaCurto(ate)}` : ''}${x.valor ? ', lance este e marque de novo' : ' e tire a marca'}`;
}
/** Os arquivos que dá para importar no Carnê-Leão: um por ano e por quem atendeu, com quantos faltam lançar. */
export interface Arquivo { ano: string; profissional_id: Id; profissional: string | null; quantos: number }
/** O que basta saber de um pagamento para marcar, venha da lista ou do arquivo. */
export type Marcavel = Pick<Lancar, 'lancamento_id' | 'profissional_id' | 'valor' | 'dia'>;
export interface ArquivoPronto { nome: string; texto: string; quantos: number; soma: Centavos; restam: number; itens: Marcavel[]; fora: { porque: Falta | 'cpf_errado' | 'mudou'; quantos: number }[] }
const FORA: Record<ArquivoPronto['fora'][number]['porque'], string> = { cpf_de_quem_pagou: 'sem o CPF de quem pagou', cpf_do_paciente: 'sem o CPF do paciente', quem_atendeu: 'sem quem atendeu', cpf_errado: 'com CPF que não existe', mudou: 'com valor que mudou depois de lançado' };
/** O que não foi no arquivo, e por quê. Nada de fora, vazio. */
export const ficouFora = (a: ArquivoPronto): string => [...a.fora.map((f) => `${f.quantos} ${FORA[f.porque]}`), a.restam ? `${a.restam} para o próximo arquivo, que leva até mil` : ''].filter(Boolean).join(', ');
/** O primeiro dia que ainda se lança, do jeito que o servidor conta: o ano passado só até fevereiro. */
export const comeco = (hoje: Dia): Dia => `${Math.max(2025, Number(hoje.slice(0, 4)) - (Number(hoje.slice(5, 7)) <= 2 ? 1 : 0))}-01-01`;

/** Entraram no caixa e no recibo do ano, e não nesta lista: a pessoa precisa saber por quê. Sem nenhuma, vazio. */
export const jaVeioPago = (v: Saude['vieram_pagos']): string => (v?.quantos ? `${plural(v.quantos, 'pagamento veio', 'pagamentos vieram')} de outro sistema já ${v.quantos === 1 ? 'pago' : 'pagos'}, ${reais(v.valor)}, e não ${v.quantos === 1 ? 'está' : 'estão'} nesta lista. Se não foram lançados na Receita quando entraram, lance por lá.` : '');
