/** O contrato de docs/API.md em tipos. Mudou lá, muda aqui no mesmo commit. */
export type Id = string;
/** Instante em RFC 3339. */
export type Instante = string;
/** Dia puro, `2026-12-21`. */
export type Dia = string;

export interface Clinica {
  id: Id;
  slug: string;
  nome: string;
  cor: string;
  suave: string;
  logo: string | null;
  fuso: string;
}
export type Cargo = 'Recepcao' | 'Profissional' | 'Enfermagem' | 'Financeiro' | 'Gerencia';
export type Permissao =
  | 'VerAgenda' | 'EditarAgenda' | 'MovimentarFila' | 'VerFichaPaciente' | 'EditarPaciente'
  | 'VerProntuario' | 'EditarProntuario' | 'Prescrever' | 'ConfigurarModulos' | 'GerenciarUsuarios';
export interface Eu {
  usuario: { id: Id; nome: string; email: string; cargo: Cargo; profissional_id: Id | null };
  clinica: Clinica;
  permissoes: string[];
  modulos: string[];
}
export interface Lista<T> {
  itens: T[];
  cursor?: string | null;
}

export type Situacao = 'marcado' | 'confirmado' | 'chegou' | 'atendimento' | 'finalizado' | 'faltou' | 'cancelado';
export interface Compromisso {
  id: Id;
  paciente: { id: Id; nome: string };
  profissional_id: Id;
  sala_id: Id | null;
  tipo_id: Id;
  inicio: Instante;
  fim: Instante;
  situacao: Situacao;
  encaixe: boolean;
  nota: string | null;
  chegou_em: Instante | null;
  comecou_em: Instante | null;
  terminou_em: Instante | null;
  versao: number;
}
export interface Profissional {
  id: Id;
  nome: string;
  curto: string;
  sala_id: Id | null;
  usuario_id: Id | null;
  tipos: { id: Id; duracao_min: number }[];
  expediente: { dia: number; de_min: number; ate_min: number }[];
}
export interface Sala { id: Id; nome: string }
export interface TipoAtendimento { id: Id; nome: string; duracao_min: number }
export interface Bloqueio {
  id: Id;
  profissional_id: Id | null;
  sala_id: Id | null;
  inicio: Instante;
  fim: Instante;
  motivo: string;
}
export interface AgendaResposta {
  agora: Instante;
  profissionais: Profissional[];
  salas: Sala[];
  tipos: TipoAtendimento[];
  compromissos: Compromisso[];
  bloqueios: Bloqueio[];
}
export interface Vaga { profissional_id: Id; sala_id: Id | null; inicio: Instante; fim: Instante }
export interface Espera {
  id: Id;
  paciente: { id: Id; nome: string };
  profissional_id: Id | null;
  tipo_id: Id;
  preferencia: string | null;
  criado_em: Instante;
  versao: number;
}

export interface PacienteCurto {
  id: Id;
  nome: string;
  nome_social: string | null;
  nascimento: Dia | null;
  telefone: string | null;
  convenio: string | null;
  convenio_validade: Dia | null;
}
export interface Paciente extends PacienteCurto {
  cpf: string | null;
  email: string | null;
  versao: number;
  proximo: Compromisso | null;
}

export type Gravidade = 'leve' | 'moderada' | 'grave' | 'desconhecida';
export interface Alergia { id: Id; substancia: string; reacao: string | null; gravidade: Gravidade }
export interface Marca {
  id: Id;
  regiao: string;
  lado: string | null;
  tipo: string | null;
  forca: number;
  desde: string | null;
  nota: string | null;
  /** Onde a pessoa tocou no corpo em 3D. Sem isto, o ponto vai para o meio da região. */
  ponto?: [number, number, number];
}
/** Achado por órgão: `e` é o estado, `t` os achados escolhidos. */
export type Exame = Record<string, { e: 'ok' | 'olho' | 'alt'; t: string[] }>;
export type TipoMedicamento = 'simples' | 'antibiotico' | 'controlado';
export interface ItemReceita {
  medicamento_id: Id | null;
  nome: string;
  unidade: string;
  tipo: TipoMedicamento;
  dose: number | null;
  vezes: number | null;
  se_precisar: boolean;
  dias: number | null;
  continuo: boolean;
  instrucao: string;
  quantidade: number | null;
  /** O mais cuidadoso entre o que a pessoa disse e o que o catálogo diz. Só vem do servidor. */
  folha?: TipoMedicamento;
}
export interface Medicamento { id: Id; nome: string; unidade: string; tipo: TipoMedicamento }
export type SituacaoReceita = 'rascunho' | 'assinada' | 'cancelada';
/** `trava`: só assina com justificativa escrita. Sem trava, basta dizer que viu. */
export interface AvisoReceita {
  id: string;
  item: number;
  tipo: 'alergia' | 'repetido';
  texto: string;
  certeza: string;
  trava: boolean;
  justificativa?: string | null;
}
export interface Receita {
  id: Id;
  paciente: { id: Id; nome: string; nome_social?: string | null; nascimento?: Dia | null };
  profissional: { id: Id; nome: string; conselho?: string | null };
  atendimento_id: Id | null;
  situacao: SituacaoReceita;
  itens: ItemReceita[];
  avisos: AvisoReceita[];
  assinada_em: Instante | null;
  resumo_hash: string | null;
  cancelada_motivo: string | null;
  versao: number;
}
export interface Adendo {
  id: Id;
  texto: string;
  autor: string | { id: Id; nome: string } | null;
  criado_em: Instante;
}
export interface Atendimento {
  id: Id;
  situacao: 'aberto' | 'encerrado';
  paciente: { id: Id; nome: string; nome_social: string | null; nascimento: Dia | null; convenio: string | null };
  alergias: Alergia[];
  profissional: { id: Id; nome: string };
  compromisso_id: Id | null;
  texto: string;
  marcas: Marca[];
  exame: Exame;
  comecou_em: Instante;
  encerrado_em: Instante | null;
  adendos: Adendo[];
  receitas: { id: Id; situacao: SituacaoReceita; itens: ItemReceita[] }[];
  versao: number;
}
export interface PassoDaLinha {
  tipo: 'atendimento' | 'receita';
  id: Id;
  quando: Instante;
  profissional: string | null;
  resumo: string | null;
  situacao: string;
}
export interface Frase { atalho: string; texto: string; minha: boolean }

export type Padrao = 'fixo' | 'ligado' | 'teste' | 'desligado' | 'em_breve';
export interface Modulo {
  grupo: string;
  id: string;
  nome: string;
  texto: string;
  padrao: Padrao;
  depende: string | null;
  estado: 'ligado' | 'teste' | 'desligado';
  cargos: Cargo[];
  usuarios: Id[];
  porcentagem: number;
  versao: number;
}
export interface PessoaEquipe { id: Id; nome: string; email: string; cargo: Cargo; ativo: boolean }
