import type { Jeito } from '../areas/sistemas';
import type { AreaId } from '../areas/tipos';
import type { NoEu } from '../ligacoes/assinatura';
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
  fuso: string;
  /** Contrato parado: tudo se lê, nada se grava. */
  suspensa?: boolean;
  /** O que a tela pública pergunta a quem chega, pelas áreas da clínica. */
  chave?: 'nascimento' | 'telefone' | 'as_duas';
  /** Quem esqueceu a senha recebe um link por e-mail. Sem isto, fala com a gerência. */
  recupera?: boolean;
}
export type Cargo = 'Recepcao' | 'Profissional' | 'Enfermagem' | 'Financeiro' | 'Gerencia';
export type Permissao =
  | 'VerAgenda' | 'EditarAgenda' | 'MovimentarFila' | 'VerFichaPaciente' | 'EditarPaciente'
  | 'VerProntuario' | 'EditarProntuario' | 'Prescrever' | 'ChecarInfusao' | 'ConfigurarModulos' | 'GerenciarUsuarios'
  | 'VerDocumentos' | 'ColherAssinaturaPaciente' | 'VenderPacote' | 'VerFinanceiro' | 'LancarAtendimento'
  | 'EditarFinanceiro' | 'VerFaturamento' | 'ConfigurarFaturamento' | 'RegistrarGlosa' | 'VerIndicadores' | 'DefinirMetas'
  | 'GerenciarLotesTiss' | 'BaixarGuia'
  | 'GerenciarEquipe' | 'VerAuditoria' | 'DesfazerDosOutros' | 'ReceberNoBalcao' | 'GerenciarCampanhas' | 'GerenciarLigacoes' | 'RegistrarRotina';
export interface Eu {
  usuario: { id: Id; nome: string; email: string; cargo: Cargo; profissional_id: Id | null; /** Falso para quem nunca criou. Servidor antigo não diz. */ tem_pin?: boolean; /** Nulo para quem não atende. */ tem_conselho?: boolean | null; /** Nulo quando a Silvea ainda não manda e-mail: não há o que pedir. */ email_confirmado?: boolean | null };
  clinica: Clinica;
  permissoes: string[];
  modulos: string[];
  /** A profissão desta pessoa, ou a principal da clínica. Quem escolhe o tipo é o painel da Silvea. */
  area?: AreaId;
  areas?: AreaId[];
  /** Sozinha não tem recepção. Quem diz também é o painel. */
  jeito?: Jeito;
  /** O prazo do teste, só para quem cuida do sistema. Passou do prazo, `dias` fica negativo e nada muda sozinho. */
  teste?: { ate: Dia; dias: number; perto: boolean; avisada: boolean } | null;
  /** A mensalidade da Silvea, também só para quem cuida do sistema. Nulo para quem ainda não assinou. */
  assinatura?: NoEu | null;
  /** Nasceu pelo site e o primeiro pagamento ainda não entrou: até lá, só a tela de pagar abre. */
  a_pagar?: boolean;
  /** A clínica tem algum convênio em uso. Sem nenhum, nada de convênio aparece. */
  convenios?: boolean;
  /** Entrou com a senha que outra pessoa deu: escolhe a própria antes de qualquer tela. */
  senha_provisoria?: boolean;
  /** Falta dizer que é você, depois de uma senha dada por outra pessoa. `livre` é a espera que já terminou. */
  prova?: 'falta' | 'espera' | 'livre' | null;
  /** Quantas coisas mexeram na sua conta e você ainda não viu. */
  avisos?: number;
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
  equipamento_id?: Id | null;
  /** Quem paga este horário. Sem convênio e sem `particular`, vale o da ficha. */
  convenio_id?: Id | null;
  particular?: boolean;
  nota: string | null;
  chegou_em: Instante | null;
  comecou_em: Instante | null;
  terminou_em: Instante | null;
  /** Quantos minutos o paciente avisou, pelo celular, que vai atrasar. */
  atraso_min?: number;
  /** Foi a própria pessoa quem confirmou ou desmarcou, no celular. */
  pelo_celular?: boolean;
  /** Foi a própria pessoa quem marcou, pelo link. */
  marcou_sozinho?: boolean;
  /** Pelo tipo de atendimento, ou porque este horário foi combinado assim. */
  por_video?: boolean;
  /** Horários marcados de uma vez para a mesma pessoa, e a vez deste entre eles. */
  serie_id?: Id | null;
  serie_n?: number | null;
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
  /** Como estão na ficha de quem atende: "Cardiologia". Servidor antigo não diz. */
  especialidades?: string[];
}
export interface Sala { id: Id; nome: string }
export interface TipoAtendimento { id: Id; nome: string; duracao_min: number; cor: string | null; por_video?: boolean; /** A mesma palavra da ficha de quem atende. */ especialidade?: string | null }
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
  equipamentos: Sala[];
  tipos: TipoAtendimento[];
  compromissos: Compromisso[];
  bloqueios: Bloqueio[];
  /** O horário da clínica por dia da semana. Nulo é a clínica que não disse: não limita ninguém. */
  aberto?: { dia: number; de_min: number; ate_min: number }[] | null;
}
export interface Vaga { profissional_id: Id; sala_id: Id | null; inicio: Instante; fim: Instante }
export type Periodo = 'manha' | 'tarde' | 'noite';
export interface Espera {
  id: Id;
  paciente: { id: Id; nome: string };
  profissional_id: Id | null;
  tipo_id: Id;
  preferencia: string | null;
  /** Dias da semana e partes do dia em que ela pode vir. Nulo é qualquer um. */
  dias?: number[] | null;
  periodos?: Periodo[] | null;
  /** Com quantos minutos de aviso ela consegue chegar. */
  aviso_min?: number | null;
  criado_em: Instante;
  versao: number;
}

export interface PacienteCurto {
  id: Id;
  nome: string;
  nome_social: string | null;
  nascimento: Dia | null;
  /** A ficha fica para leitura, e a idade para de contar. */
  falecido_em?: Dia | null;
  telefone: string | null;
  /** O nome de quem paga. Nulo é particular. */
  convenio: string | null;
  /** O vínculo. Sem ele e com nome, o convênio está só escrito: falta ligar. Servidor antigo não manda. */
  convenio_id?: Id | null;
  convenio_validade: Dia | null;
}
/** Uma linha da lista. O servidor antigo não manda as duas datas: aí as colunas não aparecem. */
export interface PacienteDaLista extends PacienteCurto { ultima?: Instante | null; proximo?: Instante | null }
export interface Paciente extends PacienteCurto {
  cpf: string | null;
  email: string | null;
  versao: number;
  proximo: Compromisso | null;
  /** Esta ficha foi juntada a outra: é a outra que vale. */
  junto_de?: { id: Id; nome: string } | null;
}

export type Gravidade = 'leve' | 'moderada' | 'grave' | 'desconhecida';
/** `trazida` veio do sistema antigo: vale como as outras, e alguém ainda precisa conferir com a pessoa. */
export interface Alergia { id: Id; substancia: string; reacao: string | null; gravidade: Gravidade; trazida?: boolean; conferida?: boolean; /** `false`: a Silvea não reconhece o nome, e não avisa por ele na receita. */ conhecida?: boolean }
/** Alguém perguntou e a pessoa disse que não tem. Some quando uma alergia é registrada. */
export interface Perguntada { em: Instante; por: string }
export interface Marca {
  id: Id;
  regiao: string;
  lado: string | null;
  tipo: string | null;
  /** Vazia quando o achado não é dor: só no animal. */
  forca: number | null;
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
  /** Vazio é ninguém disse. Quem decide a folha é o servidor, e o que a pessoa diz só a sobe. */
  tipo?: TipoMedicamento;
  /** Foi a pessoa quem tocou no tipo, porque a Silvea não conhece o nome. */
  tipo_dito?: boolean;
  /** O servidor não conhece o nome, e a receita não assina sem o tipo. Só na tela. */
  falta_tipo?: boolean;
  /** De onde sai a frase do papel. `texto`: `instrucao`, letra por letra. `campos`: dose, vezes e dias, e `instrucao` é observação. */
  jeito?: 'texto' | 'campos';
  /** A frase da consulta de onde o item veio. Mudou lá, ele se solta. */
  trecho?: string;
  /** A frase que o papel leva, quando não é `instrucao`. Só vem do servidor. */
  no_papel?: string;
  /** No item do texto, os quatro são o que o servidor entendeu da frase inteira. Vazio é que ele não leu, e vale a frase. */
  dose: number | null;
  vezes: number | null;
  se_precisar: boolean;
  dias: number | null;
  continuo: boolean;
  instrucao: string;
  quantidade: number | null;
  /** O mais cuidadoso entre o que a pessoa disse e o que o catálogo diz. Só vem do servidor. */
  folha?: TipoMedicamento;
  /** Lista da Portaria 344. Fora de C1 e C5, a receita sai no talonário oficial, à mão. */
  lista?: string;
  /** Número da notificação preenchida no talonário. */
  talonario?: string | null;
}
export interface Medicamento { id: Id; nome: string; unidade: string; tipo: TipoMedicamento }
export type SituacaoReceita = 'rascunho' | 'assinada' | 'cancelada';
/** `trava`: só assina com justificativa escrita. Sem trava, basta dizer que viu. */
export interface AvisoReceita {
  id: string;
  item: number;
  /** `especie`: só em animal, o remédio que faz mal àquela espécie. */
  /** `ritmo`: o que está escrito pede outra olhada. */
  tipo: 'alergia' | 'repetido' | 'especie' | 'ritmo';
  texto: string;
  certeza: string;
  trava: boolean;
  /** Alergia que a pessoa contou e não está na ficha, sem parentesco com os remédios: é da pessoa, e `item` não vale. */
  geral?: boolean;
  justificativa?: string | null;
}
/** `digital`: assinada com certificado. Sem ele, o papel tem a linha para assinar à mão. */
export interface PapelPronto { id: Id; digital: boolean }
/** O que a farmácia aceita. `ate` é o último dia de assinar para valer pelo celular. */
export interface Farmacia { eletronica: boolean; ate: Dia | null; texto: string }
export interface FolhaDaReceita { tipo: 'simples' | 'antimicrobiano' | 'retida' | 'controle_especial' | 'cuidado' | 'notificacao'; itens: number[]; vias: string[]; validade: string | null; farmacia?: Farmacia | null; papel: PapelPronto | null }
export interface Receita {
  id: Id;
  paciente: { id: Id; nome: string; nome_social?: string | null; nascimento?: Dia | null };
  profissional: { id: Id; nome: string; conselho?: string | null };
  atendimento_id: Id | null;
  situacao: SituacaoReceita;
  itens: ItemReceita[];
  avisos: AvisoReceita[];
  /** Prescrição de cuidado, sem remédio. */
  cuidado?: boolean;
  /** Só no rascunho: posições dos itens de nome desconhecido, em que a tela pergunta o tipo. */
  falta_tipo?: number[];
  /** Só no rascunho: o que falta em cada item para o papel valer. Só o que a norma exige, ou sem o que a frase não se entende. */
  faltas?: { item: number; oque: string; texto: string }[];
  /** Itens de nome que nem o catálogo nem a lista de marcas conhece. */
  desconhecidos?: number[];
  /** Itens cuja frase mudou, ou sumiu, na evolução de onde vieram. */
  soltos?: number[];
  /** Os itens em que o papel diz outra coisa que o pedaço da consulta de onde vieram. */
  diferem?: number[];
  assinada_em: Instante | null;
  resumo_hash: string | null;
  folhas?: FolhaDaReceita[];
  aviso_certificado?: string | null;
  cancelada_motivo: string | null;
  versao: number;
}
export interface Adendo {
  id: Id;
  texto: string;
  autor: string | { id: Id; nome: string } | null;
  criado_em: Instante;
}
/** Contada pela pessoa, de fora: não é registro. Quem registra é quem atende. */
export interface AlergiaContada { id: Id; substancia: string; reacao: string | null; em: Instante }
/** Uma alergia que outro texto da pessoa diz e a ficha não tem. De outra profissão vem só o nome, sem dia nem frase. */
export interface AlergiaEscrita { substancia: string; vezes: { id: string; em: Dia | null; de: 'consulta' | 'complemento' | 'documento' | 'resposta' | 'historico' | 'outra'; frase: string | null }[] }
/** `em`: o dia em que um texto disse que não há nenhuma. */
export interface Negada { em: Dia | null }
/** `GET /pacientes/{id}/alergias` */
export interface AlergiasDele { itens: Alergia[]; perguntada: Perguntada | null; contadas: AlergiaContada[]; escritas?: AlergiaEscrita[]; negada_no_texto?: Negada | null }
export interface Atendimento {
  id: Id;
  situacao: 'aberto' | 'encerrado';
  paciente: { id: Id; nome: string; nome_social: string | null; nascimento: Dia | null; convenio: string | null };
  alergias: Alergia[];
  alergia_perguntada?: Perguntada | null;
  /** O que a pessoa contou pelo celular e ninguém conferiu ainda. */
  alergias_contadas: AlergiaContada[];
  /** O que outro texto da pessoa diz. O desta consulta fica de fora: quem o lê é a própria tela. */
  alergias_escritas?: AlergiaEscrita[];
  alergia_negada_no_texto?: Negada | null;
  profissional: { id: Id; nome: string };
  compromisso_id: Id | null;
  texto: string;
  marcas: Marca[];
  exame: Exame;
  comecou_em: Instante;
  encerrado_em: Instante | null;
  adendos: Adendo[];
  receitas: { id: Id; situacao: SituacaoReceita; itens: ItemReceita[] }[];
  /** Encerrado no prontuário da pessoa errada: fica legível, e fora da história dela. */
  enganado_em?: Instante | null;
  enganado_motivo?: string | null;
  /** O que a IA ajudou a escrever e a pessoa conferiu. Vazio no que foi escrito à mão. */
  ajuda_ia: AjudaIa[];
  /** Quando quem foi atendido soube. */
  ajuda_ia_contada_em: Instante | null;
  versao: number;
}
/** Uma ajuda aceita: de onde a IA partiu e quantas linhas entraram. */
export interface AjudaIa { pedido_id: Id; de: 'notas' | 'conversa'; linhas: number; em: Instante }
export interface PassoDaLinha {
  /** `trazido` veio do sistema antigo. A situação dele diz o que é: evolucao, anotacao, remedio ou horario. */
  tipo: 'atendimento' | 'receita' | 'prescricao' | 'trazido';
  id: Id;
  quando: Instante;
  profissional: string | null;
  resumo: string | null;
  situacao: string;
  /** A data com as letras do sistema antigo. */
  escrito?: string;
  titulo?: string;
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
  /** A clínica não alcança: o plano não leva, está parado em todas, ou ainda não chegou nela. */
  fora?: 'area' | 'plano' | 'parado' | 'ainda_nao' | null;
}
export interface PessoaEquipe { id: Id; nome: string; email: string; cargo: Cargo; ativo: boolean }

/** Dinheiro é sempre em centavos, inteiro. */
export type Centavos = number;
export interface Procedimento { id: Id; nome: string; preco: Centavos; ativo?: boolean; versao: number }

export type FaceDente = 'O' | 'V' | 'L' | 'M' | 'D';
type Sim = 0 | 1 | boolean;
export interface DenteApi { f?: Partial<Record<FaceDente, 'carie' | 'rest'>>; falta?: Sim; polpa?: Sim; trinca?: Sim; canal?: Sim; coroa?: Sim; impl?: Sim; ponte?: Sim; nota?: string }
export type TipoCaminho = 'rest' | 'canal' | 'coroa' | 'impl' | 'ponte' | 'extr' | 'espera';
export interface PassoArcada { id: number | string; n: number; k: TipoCaminho; fora?: boolean; procedimento_id?: Id; visita?: number }
export interface ArcadaApi {
  dentes: Record<string, DenteApi>;
  plano: PassoArcada[];
  versao: number;
  mudada_em: Instante | null;
  mudada_por: string | null;
  orcamento: { id: Id; situacao: string } | null;
}
export interface OrcamentoDaArcada {
  orcamento: { id: Id; situacao: string };
  /** Preço e total vêm nulos para quem não vê dinheiro. */
  itens: { procedimento_id: Id | null; descricao: string; detalhe: Record<string, unknown> | null; preco: Centavos | null; sem_preco: boolean }[];
  total: Centavos | null;
  sem_preco: number;
}

export type TipoDocumento = 'atestado' | 'exame' | 'termo' | 'declaracao' | 'encaminhamento' | (string & {});
export type QuemAssina = 'profissional' | 'recepcao' | 'paciente' | 'os_dois';
export type SituacaoDocumento = 'rascunho' | 'emitido' | 'aguarda_paciente' | 'assinado' | 'cancelado';
export interface ModeloDocumento {
  id: Id;
  tipo: TipoDocumento;
  nome: string;
  texto: string;
  assina: QuemAssina;
  ativo: boolean;
  sozinhos: string[];
  perguntas: string[];
  /** A quem serve. Vazia serve a todas. */
  areas: AreaId[];
  /** O que o conselho ou a lei pede nesta folha. */
  normas: { nome: string; link: string }[];
  /** O texto que segue a norma, como saiu da fábrica. Vazio sem norma. */
  da_norma?: string;
  /** Texto da Silvea que um profissional ainda precisa ler. Some quando a clínica põe o dela. */
  conferir: boolean;
  mudado_em: Instante | null;
  mudado_por: string | null;
  versao: number;
}
export interface DocumentoCurto {
  id: Id;
  tipo: TipoDocumento;
  titulo: string;
  assina: QuemAssina;
  situacao: SituacaoDocumento;
  paciente: { id: Id; nome: string };
  por: string;
  quando: Instante;
  visto_em: Instante | null;
  paciente_assinou_em: Instante | null;
}
export interface Documento extends Omit<DocumentoCurto, 'paciente' | 'quando'> {
  paciente: { id: Id; nome: string; nome_social: string | null };
  profissional: { id: Id; nome: string; conselho: string | null } | null;
  atendimento_id: Id | null;
  modelo_id: Id | null;
  base: string;
  papel?: PapelPronto | null;
  aviso_certificado?: string | null;
  campos: Record<string, string>;
  faltam: string[];
  texto: string;
  emitido_em: Instante | null;
  resumo_hash: string | null;
  paciente_assinatura: { nome: string; modo: string; traco?: string | null } | null;
  cancelado_em: Instante | null;
  cancelado_motivo: string | null;
  link: { expira_em: Instante; aberto_em: Instante | null } | null;
  criado_em: Instante;
  versao: number;
}
export interface AvisoPaciente {
  id: Id;
  tipo: 'alergia' | 'cadastro' | 'orcamento';
  paciente: { id: Id; nome: string };
  assunto_id: Id | null;
  dados: Record<string, unknown>;
  criado_em: Instante;
}

export type Via = 'ev' | 'im' | 'sc' | 'vo' | 'outra';
export interface ItemInfusao {
  id: Id;
  medicamento_id: Id | null;
  medicamento: string;
  dose: string;
  diluente: string;
  volume_ml: number | null;
  minutos: number | null;
  via: Via;
  se_necessario: boolean;
  espera_min: number | null;
  observacao: string;
}
export interface Checagem {
  id: Id;
  item_id: Id;
  tipo: 'feito' | 'nao_feito';
  hora: Instante;
  motivo: string | null;
  corrige: Id | null;
  correcao: string | null;
  por: string | null;
  registrada_em: Instante;
  corrigida: boolean;
}
export type SituacaoInfusao = 'rascunho' | 'assinada' | 'em_curso' | 'encerrada' | 'suspensa';
export interface Infusao {
  id: Id;
  paciente: { id: Id; nome: string; nome_social: string | null; nascimento: Dia | null };
  profissional: { id: Id; nome: string; conselho: string | null };
  compromisso_id: Id | null;
  situacao: SituacaoInfusao;
  indicacao: string;
  orientacao: string;
  inicio: Instante | null;
  itens: ItemInfusao[];
  checagens: Checagem[];
  faltam: number;
  avisos: { id: string; item: number; tipo: 'alergia' | 'repetido' | 'ritmo' | 'via'; texto: string; trava: boolean; geral?: boolean; justificativa?: string | null }[];
  criada_em: Instante;
  assinada_em: Instante | null;
  resumo_hash: string | null;
  poltrona: number | null;
  encerrada_em: Instante | null;
  encerrada_por: string | null;
  suspensa_motivo: string | null;
  /** O que foi assinado e guardado. */
  papel: { digital: boolean } | null;
  versao: number;
}
export interface NaSala {
  id: Id;
  situacao: SituacaoInfusao;
  poltrona: number | null;
  paciente: { id: Id; nome: string; nascimento: Dia | null };
  alergias: { substancia: string }[];
  profissional: string;
  inicio: Instante | null;
  assinada_em: Instante;
  termina_em: Instante | null;
  faltam: number;
  itens: ItemInfusao[];
  checagens: Checagem[];
  versao: number;
}

/** O que o paciente respondeu antes da consulta. As respostas só chegam depois do envio. */
export interface Contada { id: string; pergunta: string; resposta: string; valor: string | number | boolean }
export interface RespostasDele {
  compromisso_id: Id;
  situacao: 'nao_comecou' | 'comecou' | 'enviada' | 'conferida';
  respostas: {
    motivo?: string | null;
    conta?: string | null;
    alergia?: 'nao' | 'sim' | 'nsei' | null;
    alergias?: { substancia: string; reacao?: string | null }[];
    sem_remedio?: boolean;
    remedios?: string[];
    chamar?: string | null;
    ajudas?: string[];
    cadastro?: Record<string, string | null>;
  } | null;
  /** As da profissão, na ordem, com o texto que a pessoa leu e a resposta já em palavras. */
  perguntas?: Contada[] | null;
  enviada_em: Instante | null;
  conferida_por: string | null;
  versao: number;
}
