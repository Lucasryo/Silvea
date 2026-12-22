import type { FichaBase } from '../cadastro/campos';
import { nomeDoCampo } from '../cadastro/campos';
import type { Horarios, PessoaDaEquipe } from '../gestao/tipos';
import { reais } from '../nucleo/dinheiro';
import { lista, plural } from '../nucleo/texto';
import type { Compromisso, Id, Procedimento } from '../nucleo/tipos';

/** Quem atende na agenda. Pode existir sem entrar no sistema. */
export interface Atende { id: Id; nome: string; curto: string; conselho: string | null; sala_id: Id | null; ativo: boolean; versao: number; horarios_futuros: number; usuario: { id: Id; nome: string } | null; tipos: { id: Id; duracao_min: number }[]; expediente: { dia: number; de_min: number; ate_min: number }[] }
/** O que a clínica já tem, buscado de verdade. Nenhum passo se marca à mão. */
export interface Casa { dados: FichaBase | null; equipe: PessoaDaEquipe[]; atendem: Atende[]; horarios: Horarios | null; precos: Procedimento[]; pacientes: number; mais: boolean; marcado: Compromisso | null }
export const VAZIA: Casa = { dados: null, equipe: [], atendem: [], horarios: null, precos: [], pacientes: 0, mais: false, marcado: null };

export type Etapa = 'dados' | 'equipe' | 'horarios' | 'pacientes' | 'marcar';
export const ETAPAS: { v: Etapa; t: string; curto: string }[] = [
  { v: 'dados', t: 'Dados da clínica', curto: 'Dados' },
  { v: 'equipe', t: 'Quem atende e quem ajuda', curto: 'Equipe' },
  { v: 'horarios', t: 'Horários e preços', curto: 'Preços' },
  { v: 'pacientes', t: 'Trazer os pacientes', curto: 'Pacientes' },
  { v: 'marcar', t: 'O primeiro horário', curto: 'Marcar' },
];
const atendem = (c: Casa): Atende[] => c.atendem.filter((a) => a.ativo);
const precos = (c: Casa): Procedimento[] => c.precos.filter((p) => p.ativo !== false);
export const FEITO: Record<Etapa, (c: Casa) => boolean> = {
  dados: (c) => Boolean(c.dados && !c.dados.faltam.documento?.length),
  equipe: (c) => atendem(c).length > 0,
  horarios: (c) => Boolean(c.horarios?.dias.length) && precos(c).length > 0,
  pacientes: (c) => c.pacientes > 0,
  marcar: (c) => Boolean(c.marcado),
};
export const feitas = (c: Casa): Etapa[] => ETAPAS.map((e) => e.v).filter((e) => FEITO[e](c));
/** O próximo que falta depois deste, ou o primeiro que ficou para trás. Nulo quando acabou. */
export function proxima(c: Casa, de?: Etapa): Etapa | null {
  const ordem = ETAPAS.map((e) => e.v);
  const i = de ? ordem.indexOf(de) + 1 : 0;
  return [...ordem.slice(i), ...ordem.slice(0, i)].find((e) => e !== de && !FEITO[e](c)) ?? (de && !FEITO[de](c) ? de : null);
}
/** A linha embaixo de cada passo: o que já existe, ou o que falta, nunca uma promessa. */
export function diz(e: Etapa, c: Casa): string {
  const a = atendem(c), p = precos(c);
  if (e === 'dados') {
    const f = c.dados?.faltam.documento ?? [];
    return f.length ? (f.length > 3 ? 'O que sai em todo papel' : `Falta ${lista(f.map(nomeDoCampo))}`) : 'Todo papel já sai completo';
  }
  if (e === 'equipe') return a.length ? `${plural(a.length, 'pessoa atende', 'pessoas atendem')}, ${plural(c.equipe.filter((x) => x.ativo).length, 'tem acesso', 'têm acesso')}` : 'Quem aparece na agenda';
  if (e === 'horarios') return p.length ? (p.length === 1 ? `${p[0]!.nome} por ${reais(p[0]!.preco)}` : `${p.length} preços na tabela`) : 'Quando abre e quanto custa';
  if (e === 'pacientes') return c.pacientes ? `${c.mais ? 'Mais de ' : ''}${plural(c.pacientes, 'paciente', 'pacientes')} na clínica` : 'Da planilha, ou um por um';
  return c.marcado ? `${c.marcado.paciente.nome}, o primeiro` : 'Um horário de verdade na agenda';
}
