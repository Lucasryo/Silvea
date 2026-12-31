/** As clínicas de exemplo dos testes e da demonstração do site, e o que cada cargo pode, como no servidor. */
import type { Permissao } from '../nucleo/tipos';
import type { Contexto } from './entende';

const DE = {
  profissional: ['RegistrarRotina', 'VerAgenda', 'MovimentarFila', 'VerFichaPaciente', 'VerProntuario', 'EditarProntuario', 'VerDocumentos', 'ColherAssinaturaPaciente', 'Prescrever'],
  recepcao: ['RegistrarRotina', 'VerAgenda', 'EditarAgenda', 'MovimentarFila', 'VerFichaPaciente', 'EditarPaciente', 'VerDocumentos', 'VenderPacote', 'LancarAtendimento', 'GerenciarCampanhas', 'ReceberNoBalcao'],
  financeiro: ['VerAgenda', 'VerFichaPaciente', 'VerDocumentos', 'VerFinanceiro', 'EditarFinanceiro', 'ReceberNoBalcao'],
} as const;
const equipe: Contexto['equipe'] = [
  { id: 'marina', nome: 'Dra. Marina Falcão', cargo: 'Profissional' }, { id: 'davi', nome: 'Dr. Davi Arantes', cargo: 'Profissional' }, { id: 'paula', nome: 'Enf. Paula Reis', cargo: 'Enfermagem' },
  { id: 'bia', nome: 'Bia Moura', cargo: 'Recepcao' }, { id: 'nico', nome: 'Nico Tavares', cargo: 'Financeiro' }, { id: 'sofia', nome: 'Sofia Lins', cargo: 'Gerencia' },
];
const base: Omit<Contexto, 'pode'> = {
  hoje: '2026-12-21', minuto: 620, tem: () => true, receita: true, exame: true, sozinho: false, eu: { id: 'marina', profissional_id: 'p-marina' }, equipe,
  profissionais: [{ id: 'p-marina', nome: 'Dra. Marina Falcão' }, { id: 'p-davi', nome: 'Dr. Davi Arantes' }, { id: 'p-paula', nome: 'Enf. Paula Reis' }],
  tipos: [{ id: 't-consulta', nome: 'Consulta' }, { id: 't-retorno', nome: 'Retorno' }, { id: 't-exame', nome: 'Exame' }, { id: 't-proc', nome: 'Procedimento' }],
};
const pode = (...l: (readonly string[])[]) => (p: Permissao): boolean => l.some((x) => x.includes(p));
/** Dra. Marina, na Lumiar: atende e não mexe na agenda. */
export const medica: Contexto = { ...base, pode: pode(DE.profissional) };
/** A dona que também atende: pode tudo. */
export const dona: Contexto = { ...base, pode: pode(DE.profissional, DE.recepcao, DE.financeiro) };
export const recepcao: Contexto = { ...base, receita: true, eu: { id: 'bia', profissional_id: null }, pode: pode(DE.recepcao) };
export const financeiro: Contexto = { ...base, eu: { id: 'nico', profissional_id: null }, pode: pode(DE.financeiro) };
/** Inara Veiga, sozinha: psicologia não receita nem pede exame, e não há a quem mandar recado. */
export const psicologa: Contexto = {
  ...base, receita: false, exame: false, sozinho: true, eu: { id: 'inara', profissional_id: 'p-inara' }, equipe: [{ id: 'inara', nome: 'Inara Veiga', cargo: 'Gerencia' }], profissionais: [{ id: 'p-inara', nome: 'Inara Veiga' }],
  tipos: [{ id: 't-sessao', nome: 'Sessão' }, { id: 't-primeira', nome: 'Primeira conversa' }], pode: pode(DE.profissional, DE.recepcao, DE.financeiro),
};
export const nutri: Contexto = { ...psicologa, exame: true, eu: { id: 'lia', profissional_id: 'p-lia' }, equipe: [{ id: 'lia', nome: 'Lia Prado', cargo: 'Gerencia' }], profissionais: [{ id: 'p-lia', nome: 'Lia Prado' }], tipos: [{ id: 't-primeira', nome: 'Primeira consulta' }, { id: 't-retorno', nome: 'Retorno' }] };
export const veterinaria: Contexto = { ...dona, eu: { id: 'yara', profissional_id: 'p-yara' }, profissionais: [{ id: 'p-yara', nome: 'Dra. Yara Monte' }], equipe: [{ id: 'yara', nome: 'Dra. Yara Monte', cargo: 'Gerencia' }, { id: 'lu', nome: 'Luan Prates', cargo: 'Recepcao' }], tipos: [{ id: 't-consulta', nome: 'Consulta' }, { id: 't-vacina', nome: 'Vacina' }, { id: 't-retorno', nome: 'Retorno' }, { id: 't-banho', nome: 'Banho e tosa' }] };
export const estetica: Contexto = { ...dona, receita: false, exame: false, eu: { id: 'noemi', profissional_id: 'p-noemi' }, profissionais: [{ id: 'p-noemi', nome: 'Dra. Noemi Prata' }], tipos: [{ id: 't-aval', nome: 'Avaliação' }, { id: 't-botox', nome: 'Toxina botulínica' }, { id: 't-limpeza', nome: 'Limpeza de pele' }] };
export const dentista: Contexto = { ...dona, eu: { id: 'taina', profissional_id: 'p-taina' }, profissionais: [{ id: 'p-taina', nome: 'Dra. Tainá Rocha' }], tipos: [{ id: 't-aval', nome: 'Avaliação' }, { id: 't-canal', nome: 'Canal' }, { id: 't-limpeza', nome: 'Limpeza' }] };
