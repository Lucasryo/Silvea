import { sessao } from '../nucleo/sessao.svelte';
import { lista, plural } from '../nucleo/texto';
import type { Centavos, Dia, Id } from '../nucleo/tipos';

/** Onde o dado mora. Corrigido lá, vale para todas as guias. */
export type Onde = 'convenio' | 'servico' | 'clinica' | 'paciente' | 'profissional' | 'guia';
export interface Campo {
  /** O número do campo na guia da operadora. */
  n: string; nome: string; valor: string; diz?: string | null; tam: number; onde: Onde; tabela?: string | null;
  falta: boolean; /** Suposição da Silvea. */ confira: boolean; /** Escrito só nesta guia. */ mudou: boolean; muda: boolean; sugere?: string | null;
}
export interface Secao { titulo: string; linhas: Campo[][] }
export interface Guia {
  id: Id; numero: string; versao: number; consulta: boolean; convenio_id: Id; convenio: string; producao_id: Id | null; compromisso_id: Id | null;
  paciente_id: Id; paciente: string; profissional_id: Id; profissional: string; servico: string; dia: Dia; valor: Centavos; entregue: boolean;
  digitada_em: string | null; digitada_por: string | null; faltam: { nome: string; onde: Onde }[]; secoes: Secao[];
}
export type Tabelas = Record<string, [string, string][]>;
export interface Guias { guias: Guia[]; mais: boolean; tabelas: Tabelas }
export interface Espera { id: Id; nome: string; n: number; digitadas: number }

/** Quem prepara guia. O caminho do dinheiro continua de quem vê o dinheiro. */
export const fazGuia = (): boolean => sessao.pode('ReceberNoBalcao') || sessao.pode('GerenciarLotesTiss') || sessao.pode('EditarFinanceiro');
export const veConta = (): boolean => sessao.pode('VerFaturamento') || sessao.pode('VerFinanceiro');

/** No papel, o alto da guia começa pela direita. Na tela, pelo número. */
export const daSecao = (s: Secao): Campo[] => (s.titulo ? s.linhas.flat() : s.linhas.flat().sort((a, b) => parseInt(a.n, 10) - parseInt(b.n, 10)));
export const camposDe = (g: Guia): Campo[] => g.secoes.flatMap(daSecao);
/** Campo vazio que ninguém exige não entra na fila de copiar, nem ocupa a vista. */
export const naFila = (c: Campo): boolean => c.valor !== '' || c.falta;
export const copiaveis = (g: Guia): Campo[] => camposDe(g).filter((c) => c.valor !== '');
/** O próximo que ainda não foi copiado, na ordem da guia e dando a volta. Nulo é que acabou. */
export function proximo(campos: Campo[], feitos: ReadonlySet<string>, de: string | null): string | null {
  const i = campos.findIndex((c) => c.n === de);
  return [...campos.slice(i + 1), ...campos.slice(0, i + 1)].find((c) => c.valor !== '' && !feitos.has(c.n))?.n ?? null;
}
/** A próxima guia por digitar depois desta, dando a volta. */
export function outra(gs: Guia[], de: Id): Guia | null {
  const i = gs.findIndex((g) => g.id === de);
  return [...gs.slice(i + 1), ...gs.slice(0, Math.max(i, 0))].find((g) => !g.digitada_em) ?? null;
}

/** Onde se conserta, para quem pode abrir. */
export function lugarDe(onde: Onde, g: Pick<Guia, 'convenio_id' | 'paciente_id'>): { t: string; vai: string } | null {
  const combina = sessao.pode('ConfigurarFaturamento') && veConta();
  if (onde === 'convenio') return combina ? { t: 'Cadastro do convênio', vai: `/convenios/${g.convenio_id}/cadastro` } : null;
  if (onde === 'servico') return combina ? { t: 'Regras do convênio', vai: `/convenios/${g.convenio_id}/regras?guia=1` } : null;
  if (onde === 'clinica') return sessao.pode('ConfigurarModulos') ? { t: 'Dados da clínica', vai: '/clinica' } : null;
  if (onde === 'paciente') return sessao.pode('EditarPaciente') ? { t: 'Ficha do paciente', vai: `/pacientes/${g.paciente_id}` } : null;
  return null;
}
const DONO: Record<Onde, string> = { convenio: 'no cadastro do convênio', servico: 'nas regras do convênio', clinica: 'nos dados da clínica', paciente: 'na ficha da pessoa', profissional: 'no carimbo de quem atende', guia: 'nesta guia' };
export const donoDe = (o: Onde): string => DONO[o];

/** O que falta fora da guia e qualquer pessoa que a prepara pode dizer, no corpo de `PUT /guias/{id}/cadastro`. */
const NO_CADASTRO: Record<string, string> = { 'Registro ANS': 'registro_ans', 'Código na operadora': 'codigo_na_operadora', 'Código CBO': 'cbo', Tabela: 'tabela', 'Código do procedimento': 'codigo' };
const deCadastro = (f: { nome: string; onde: Onde }): boolean => f.nome in NO_CADASTRO && f.onde !== 'guia';
export interface NoCadastro extends Campo { chave: string }
/** Os campos do cadastro que faltam nesta guia, um de cada: a guia de serviço repete alguns. */
export const doCadastro = (g: Guia): NoCadastro[] => camposDe(g).filter((c, i, v) => c.falta && deCadastro(c) && v.findIndex((x) => x.nome === c.nome) === i).map((c) => ({ ...c, chave: NO_CADASTRO[c.nome]! }));
/** A guia sem o que já se pede no cadastro: o que sobra é dela, da ficha ou da clínica. */
export const semCadastro = (gs: Guia[]): Guia[] => gs.map((g) => ({ ...g, faltam: g.faltam.filter((f) => !deCadastro(f)) }));

export interface Branco { nome: string; onde: Onde; guias: Guia[] }
/** O que sai em branco no maço: o mesmo campo em trinta guias é um conserto só, e o que resolve mais vem primeiro. */
export function brancos(gs: Guia[]): Branco[] {
  const m = new Map<string, Branco>();
  for (const g of gs)
    for (const f of g.faltam) {
      const k = `${f.onde}${f.nome}${f.onde === 'paciente' ? g.paciente_id : f.onde === 'guia' ? g.id : f.onde === 'profissional' ? g.profissional_id : ''}`;
      const b = m.get(k) ?? { ...f, guias: [] };
      b.guias.push(g);
      m.set(k, b);
    }
  return [...m.values()].sort((a, b) => b.guias.length - a.guias.length);
}
/** Os que se consertam no mesmo lugar: uma linha só, com todas as guias que ele arruma. */
export function juntos(l: Branco[]): (Branco & { quantos: number })[] {
  const m = new Map<string, Branco[]>();
  for (const b of l) {
    const k = `${b.onde}${b.onde === 'convenio' || b.onde === 'servico' || b.onde === 'clinica' ? '' : deQuem(b)}`;
    m.set(k, [...(m.get(k) ?? []), b]);
  }
  return [...m.values()].map((v) => ({ ...v[0]!, quantos: v.length, nome: lista(v.map((b) => b.nome)), guias: [...new Set(v.flatMap((b) => b.guias))] }));
}
/** De quem é o branco, quando não é da clínica toda. */
export const deQuem = (b: Branco): string => (b.onde === 'paciente' || b.onde === 'guia' ? b.guias[0]!.paciente : b.onde === 'profissional' ? b.guias[0]!.profissional : plural(b.guias.length, 'guia', 'guias'));

/** O que a Silvea faz e o que continua no portal. A mesma frase em todo lugar. */
export const NO_PORTAL = 'A Silvea prepara a guia e cuida dos prazos e do pagamento. O envio, e o pedido de senha, você ainda faz no portal da operadora.';
