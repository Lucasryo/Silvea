import type { Contexto, Faz, ParaQuem, Passo } from '../faz/entende';
import type { Cargo, Dia, Id } from '../nucleo/tipos';
import type { Forma } from '../dinheiro/tipos';

/**
 * O segundo leitor. As regras leem primeiro, aqui no aparelho; a IA só entra quando elas não entendem, e só devolve os
 * mesmos passos. Ela nunca faz nada: tudo que vem daqui espera o toque da pessoa.
 */
export interface PassoLido {
  faz: Faz; frase: string; quem?: string; dela?: boolean; prof?: Id; tipo?: Id; dia?: Dia; ate?: Dia; hora?: number; turno?: 'manha' | 'tarde' | 'noite'; encaixe?: boolean;
  dias?: number; exames?: string; area?: string; motivo?: string; valor?: number; forma?: Forma; para?: string; texto?: string; item?: string; quantidade?: number; minutos?: number;
  remedios?: { nome: string; como: string }[];
}
export interface Lido { passos: PassoLido[]; pergunta?: { tema: string; de: Dia; ate: Dia; quem?: string } | null; fala?: string | null }
const TURNO = { manha: { de: 0, ate: 720, diz: 'de manhã' }, tarde: { de: 720, ate: 1080, diz: 'à tarde' }, noite: { de: 1080, ate: 1440, diz: 'à noite' } };

const CARGOS: [string, Cargo, string][] = [['Recepcao', 'Recepcao', 'Recepção'], ['Financeiro', 'Financeiro', 'Financeiro'], ['Enfermagem', 'Enfermagem', 'Enfermagem'], ['Gerencia', 'Gerencia', 'Gerência']];
function paraQuem(v: string, c: Contexto): ParaQuem | undefined {
  if (v === 'todos') return { todos: true, nome: 'Toda a equipe' };
  const k = CARGOS.find(([x]) => x === v);
  if (k) return { cargo: k[1], nome: k[2] };
  const p = c.equipe.find((x) => x.id === v);
  return p && { id: p.id, nome: p.nome };
}
/** O mesmo passo que as regras devolveriam. Id que não é desta clínica cai fora, mesmo o servidor já tendo peneirado. */
export function vira(x: PassoLido, c: Contexto): Passo {
  const d = <T>(v: T | undefined | null): { v: T; trecho: string } | undefined => (v === undefined || v === null || v === '' ? undefined : { v, trecho: '' });
  const p: Passo = { faz: x.faz, frase: x.frase };
  const poe = <K extends keyof Passo>(k: K, v: Passo[K] | undefined): void => {
    if (v !== undefined) p[k] = v;
  };
  poe('quem', d(x.quem));
  if (x.dela && !x.quem) p.dela = { v: true, trecho: '' };
  poe('prof', c.profissionais.some((y) => y.id === x.prof) ? d(x.prof) : undefined);
  poe('tipo', c.tipos.some((y) => y.id === x.tipo) ? d(x.tipo) : undefined);
  poe('dia', d(x.dia));
  poe('ate', d(x.ate));
  poe('hora', d(x.hora));
  poe('turno', x.turno && TURNO[x.turno] ? { v: TURNO[x.turno], trecho: '' } : undefined);
  if (x.encaixe) p.encaixe = { v: true, trecho: '' };
  poe('dias', d(x.dias));
  poe('exames', d(x.exames));
  poe('area', d(x.area));
  poe('motivo', d(x.faz === 'mensagem' && x.motivo ? 'confirmacao' : x.motivo));
  poe('valor', d(x.valor));
  poe('forma', d(x.forma));
  poe('para', x.para ? d(paraQuem(x.para, c)) : undefined);
  poe(x.faz === 'espera' ? 'pode' : 'texto', d(x.texto));
  poe('item', d(x.item));
  poe('quantidade', d(x.quantidade));
  poe('minutos', d(x.minutos));
  if (x.remedios?.length) p.remedios = x.remedios.map((r) => ({ nome: r.nome, como: r.como, trecho: '' }));
  return p;
}
