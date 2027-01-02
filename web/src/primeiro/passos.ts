import { pal } from '../areas/palavras.svelte';
import type { FichaBase } from '../cadastro/campos';
import { naFolha } from '../cadastro/campos';
import type { Horarios, PessoaDaEquipe } from '../gestao/tipos';
import { dias } from '../config/abre';
import { reais } from '../nucleo/dinheiro';
import { alta } from '../nucleo/tempo';
import { lista, plural } from '../nucleo/texto';
import type { Compromisso, Id } from '../nucleo/tipos';
import type { Coisa, Tipo } from '../salas/catalogo';
import type { Respostas } from './respostas';

/** Quem atende na agenda. Pode existir sem entrar no sistema. */
export interface Atende { id: Id; nome: string; curto: string; conselho: string | null; sala_id: Id | null; ativo: boolean; versao: number; horarios_futuros: number; usuario: { id: Id; nome: string } | null; tipos: { id: Id; duracao_min: number }[]; expediente: { dia: number; de_min: number; ate_min: number }[] }
/** O que a clínica já tem, buscado de verdade. Nenhum passo se marca à mão. */
export interface Casa { dados: FichaBase | null; equipe: PessoaDaEquipe[]; atendem: Atende[]; horarios: Horarios | null; salas: Coisa[]; tipos: Tipo[]; pacientes: number; mais: boolean; marcado: Compromisso | null; /** A clínica já marcou ou atendeu alguém, mesmo que o horário não esteja por perto. */ comecou: boolean; /** Quem está na tela atende, e a profissão assina com registro que ainda não está na ficha. */ semRegistro: boolean; /** As três respostas. Sem elas, nada de convênio nem de outro sistema aparece. */ respostas: Respostas | null; /** Já há um convênio na clínica. */ convenio: boolean }
export const VAZIA: Casa = { dados: null, equipe: [], atendem: [], horarios: null, salas: [], tipos: [], pacientes: 0, mais: false, marcado: null, comecou: false, semRegistro: false, respostas: null, convenio: false };

export type Etapa = 'trazer' | 'salas' | 'precos' | 'convenio' | 'equipe' | 'marcar' | 'dados';
export interface Passo { v: Etapa; t: string; curto: string }
/** Primeiro o que põe alguém na agenda. O que só o papel pede fica para o fim. */
const TODOS: Passo[] = [
  { v: 'trazer', get t() { return `Trazer os seus ${pal.uns}`; }, curto: 'Trazer' },
  { v: 'salas', get t() { return pal.sozinho ? 'O seu horário' : 'Salas e horário'; }, get curto() { return pal.sozinho ? 'Horário' : 'Salas'; } },
  { v: 'precos', t: 'Quanto custa cada atendimento', curto: 'Preços' },
  { v: 'convenio', t: 'Os seus convênios', curto: 'Convênio' },
  { v: 'equipe', get t() { return pal.sozinho ? 'O seu registro' : 'Quem trabalha com você'; }, get curto() { return pal.sozinho ? 'Registro' : 'Equipe'; } },
  { v: 'marcar', get t() { return `O primeiro ${pal.um}`; }, curto: 'Marcar' },
  { v: 'dados', t: 'O que sai no papel', curto: 'Papel' },
];
const atendem = (c: Casa): Atende[] => c.atendem.filter((a) => a.ativo);
/** O passo que só aparece para quem respondeu que precisa dele. */
const CABE: Partial<Record<Etapa, (c: Casa) => boolean>> = {
  trazer: (c) => c.respostas?.vem === 'sistema',
  convenio: (c) => c.respostas?.recebe === 'convenio' || c.respostas?.recebe === 'os_dois',
  // Quem trabalha sozinho e já tem a própria agenda não passa por equipe.
  equipe: (c) => !pal.sozinho || !atendem(c).length,
};
/** Os passos desta clínica. */
export const etapas = (c: Casa): Passo[] => TODOS.filter((e) => CABE[e.v]?.(c) ?? true);
const salas = (c: Casa): Coisa[] => c.salas.filter((s) => s.ativo);
const precos = (c: Casa): Tipo[] => c.tipos.filter((t) => t.ativo && t.preco !== null);
/** Quem tem acesso, e quem só atende sem entrar no sistema. */
const gente = (c: Casa): number => c.equipe.filter((p) => p.ativo).length + atendem(c).filter((a) => !a.usuario).length;
/** Disse que tem equipe, e por enquanto só há uma pessoa: ela não conta como equipe. */
export const semNinguem = (c: Casa): boolean => !pal.sozinho && gente(c) < 2;
/** O que falta para o papel sair certo. O telefone ajuda e não segura ninguém. */
export const faltaNoPapel = (f: FichaBase | null): string[] => (f?.faltam.documento ?? []).filter((x) => x !== 'telefone');
export const FEITO: Record<Etapa, (c: Casa) => boolean> = {
  dados: (c) => Boolean(c.dados) && !faltaNoPapel(c.dados).length && !c.semRegistro,
  // A clínica nasce com uma sala e de segunda a sexta. Só conta quando alguém mexeu, ou disse que é isso mesmo.
  salas: (c) => Boolean(c.horarios?.dias.length) && salas(c).length > 0 && (c.salas.length > 1 || c.salas.some((s) => s.versao > 1)),
  // Quem seguiu sozinha e já fez um passo de depois não volta para cá. Paciente trazido de outro sistema veio antes, e não conta.
  equipe: (c) => atendem(c).length > 0 && (!semNinguem(c) || FEITO.marcar(c) || (c.pacientes > 0 && c.respostas?.vem !== 'sistema')),
  precos: (c) => precos(c).length > 0,
  convenio: (c) => c.convenio,
  trazer: (c) => c.pacientes > 0,
  marcar: (c) => c.comecou || Boolean(c.marcado),
};
export const feitas = (c: Casa): Etapa[] => etapas(c).map((e) => e.v).filter((e) => FEITO[e](c));
/** O próximo que falta depois deste, ou o primeiro que ficou para trás. Nulo quando acabou. */
export function proxima(c: Casa, de?: Etapa): Etapa | null {
  const ordem = etapas(c).map((e) => e.v);
  const i = de ? ordem.indexOf(de) + 1 : 0;
  return [...ordem.slice(i), ...ordem.slice(0, i)].find((e) => e !== de && !FEITO[e](c)) ?? (de && !FEITO[de](c) ? de : null);
}
/** A linha embaixo de cada passo: o que já existe, ou o que falta, nunca uma promessa. */
export function diz(e: Etapa, c: Casa): string {
  const a = atendem(c), p = precos(c);
  if (e === 'dados') {
    const f = faltaNoPapel(c.dados);
    if (c.semRegistro && f.length < 4) return `Falta ${lista(['o seu registro', ...f.map(naFolha)])}`;
    return f.length ? (f.length > 3 ? 'Endereço, documento e registro' : `Falta ${lista(f.map(naFolha))}`) : c.dados?.faltam.documento?.length ? 'Pronto. O telefone pode entrar depois' : 'Todo papel já sai completo';
  }
  if (e === 'salas' && pal.sozinho) return FEITO.salas(c) ? alta(dias(c.horarios!.dias.map((d) => d.dia))) : 'Os dias e as horas em que você atende';
  if (e === 'salas') return FEITO.salas(c) ? `${plural(salas(c).length, 'sala', 'salas')}, ${dias(c.horarios!.dias.map((d) => d.dia))}` : 'Onde se atende e quando abre';
  if (e === 'equipe' && pal.sozinho) return a.length ? (a[0]!.conselho ?? a[0]!.nome) : 'Abre a sua agenda e o prontuário';
  if (e === 'equipe' && a.length && semNinguem(c)) return FEITO.equipe(c) ? 'Só você, por enquanto' : 'Quem mais entra no sistema';
  if (e === 'equipe') return a.length ? `${plural(a.length, 'pessoa atende', 'pessoas atendem')}, ${plural(c.equipe.filter((x) => x.ativo).length, 'tem acesso', 'têm acesso')}` : 'Quem aparece na agenda';
  if (e === 'trazer') return c.pacientes ? `${c.mais ? 'Mais de ' : ''}${plural(c.pacientes, pal.um, pal.uns)} na clínica` : 'Uma planilha ou o arquivo do outro sistema';
  if (e === 'convenio') return c.convenio ? 'Já dá para marcar por convênio' : 'Quais você atende e quanto pagam';
  if (e === 'precos') return p.length ? (p.length === 1 ? `${p[0]!.nome} por ${reais(p[0]!.preco!)}` : `${p.length} atendimentos com preço`) : 'Quanto dura e quanto custa';
  if (c.marcado) return `${c.marcado.paciente.nome}, o primeiro`;
  if (c.comecou) return 'A agenda já anda';
  return c.pacientes ? `${c.mais ? 'Mais de ' : ''}${plural(c.pacientes, pal.um, pal.uns)} na clínica, falta marcar` : 'Um horário de verdade na agenda';
}
