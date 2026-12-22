import type { Dia, Id, Instante } from '../nucleo/tipos';

export interface FichaCurta { id: Id; nome: string; nascimento: Dia | null; telefone: string | null; com_cpf: boolean; criada_em: Instante; versao: number; horarios: number }
export interface Par { iguais: ('nome' | 'nascimento' | 'telefone')[]; fichas: [FichaCurta, FichaCurta] }
export interface LadoDaPrevia { id: Id; nome: string; nascimento: Dia | null; telefone: string | null; email: string | null; convenio: string | null; com_cpf: boolean; criada_em: Instante; versao: number }
export interface Levou { tabela: string; nome: string; quantos: number }
export interface Previa { sai: LadoDaPrevia; fica: LadoDaPrevia; vai_junto: Levou[]; avisos: string[]; impede: { codigo: string; mensagem: string } | null }
export interface Juncao { id: Id; sai: { id: Id; nome: string }; fica: { id: Id; nome: string }; motivo: string; levou: Levou[] | null; completou: string[]; feita_por: string; feita_em: Instante; desfeita_em: Instante | null; desfeita_motivo: string | null; versao: number }

/** Fica a mais usada. Empatou, fica a mais antiga: é a que a equipe conhece. */
export function quemFica(a: FichaCurta, b: FichaCurta): { sai: Id; fica: Id } {
  const fica = a.horarios === b.horarios ? (a.criada_em <= b.criada_em ? a : b) : a.horarios > b.horarios ? a : b;
  return { fica: fica.id, sai: fica === a ? b.id : a.id };
}
export const chaveDoPar = (p: Par): string => p.fichas.map((f) => f.id).sort().join('|');

type Campo = 'nome' | 'nascimento' | 'telefone' | 'email' | 'convenio' | 'com_cpf';
/** Como fica cada campo: vale o da ficha que fica, e o que nela está vazio vem da outra. */
export function comoFica(p: Previa): { k: Campo; sai: string | boolean | null; fica: string | boolean | null; vem: boolean; diferente: boolean }[] {
  return (['nome', 'nascimento', 'telefone', 'email', 'convenio', 'com_cpf'] as const).map((k) => {
    const [s, f] = [p.sai[k] || null, p.fica[k] || null];
    return { k, sai: s, fica: f, vem: Boolean(s && !f), diferente: Boolean(s && f && s !== f) };
  });
}
