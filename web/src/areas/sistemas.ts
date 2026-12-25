import type { AreaId } from './tipos';

/**
 * Um sistema por profissão. O painel da Silvea escolhe o tipo na venda; daqui saem o menu, a consulta e as palavras.
 * Mudar a cara de uma profissão é mudar a linha dela, e nenhuma outra sente.
 */
export type ParteId = 'texto' | 'boca' | 'medidas' | 'plano' | 'entrega' | 'exame' | 'vacinas' | 'remedios' | 'internacao' | 'escalas' | 'sigilosa' | 'tratamento' | 'mapa' | 'casa' | 'ontem' | 'relacoes' | 'tempo' | 'cirurgia' | 'fotos' | 'pes' | 'garganta' | 'comodos' | 'cuidado' | 'imagens' | 'calculos';
export interface Parte {
  id: ParteId;
  nome: string;
  /** Sem ele ligado, a parte não aparece. */
  modulo?: string;
  /** Usa a largura toda. Nas outras, o texto do dia continua ao lado. */
  largo?: boolean;
  /** As fichas do servidor que moram nesta parte. */
  fichas?: string[];
}
export interface Sistema {
  id: AreaId;
  nome: string;
  /** Como a profissão chama o encontro. As duas palavras são femininas: o artigo serve para as duas. */
  ato: 'consulta' | 'sessão';
  /** O conselho de quem atende. Sem ele, a profissão não tem um. */
  conselho?: string;
  /** O que a consulta tem dentro, em ordem. A primeira é sempre onde se escreve. */
  partes: Parte[];
  /** As telas do dia, em ordem. O dinheiro e a gestão vêm depois, iguais para todas. */
  menu: string[];
  /** O nome da tela, quando a profissão usa outro. */
  nomes?: Record<string, string>;
  /** Mostra o corpo em 3D ao lado do texto. */
  corpo?: boolean;
  /** Pergunta de alergia em toda consulta. Sem isto, ela só aparece quando existe. */
  alergia?: boolean;
  /** Receita de remédio faz parte da profissão. */
  receita?: boolean;
  /** Prescreve prática, orientação e encaminhamento, em folha assinada. Nunca remédio. */
  cuidado?: boolean;
  /** Atende com conversa e papel: o Estoque não entra no menu. */
  semMaterial?: boolean;
}
/** Como a casa trabalha. Quem atende sozinha não tem recepção, recado interno nem sala para dividir. */
export type Jeito = 'sozinho' | 'equipe';
const FOTOS: Parte = { id: 'fotos', nome: 'Antes e depois', modulo: 'fotos_comparadas', largo: true };
/** O que chega dos aparelhos de imagem. Só quem tem aparelho liga. */
const IMAGENS: Parte = { id: 'imagens', nome: 'Imagens', modulo: 'imagens', largo: true };
/** A conta que se faria num site, pronta com o que já está na ficha. */
const CONTAS: Parte = { id: 'calculos', nome: 'Contas', modulo: 'calculos', largo: true };
const TRATA: Parte = { id: 'tratamento', nome: 'Tratamento', modulo: 'sessoes_fisio' };
const CASA: Parte = { id: 'casa', nome: 'Em casa', modulo: 'para_casa' };
const FIM = ['documentos', 'contatos', 'interno'];
const DE_SESSAO = ['agenda', 'atendimento', 'pacientes', 'tratamentos', ...FIM];

export const SISTEMAS: Record<AreaId, Sistema> = {
  medica: {
    id: 'medica', nome: 'Clínica médica', ato: 'consulta', conselho: 'CRM', corpo: true, alergia: true, receita: true,
    partes: [{ id: 'texto', nome: 'Evolução' }, CONTAS, IMAGENS],
    menu: ['agenda', 'atendimento', 'pacientes', 'receita', 'infusao', 'vacinas', ...FIM],
  },
  odonto: {
    id: 'odonto', nome: 'Odontologia', ato: 'consulta', conselho: 'CRO', alergia: true, receita: true,
    partes: [{ id: 'texto', nome: 'Evolução' }, { id: 'boca', nome: 'Boca e plano', modulo: 'arcada_3d', largo: true }, IMAGENS],
    menu: ['agenda', 'atendimento', 'arcada', 'pacientes', 'orcamentos', 'receita', ...FIM],
    nomes: { arcada: 'Boca em 3D' },
  },
  nutricao: {
    id: 'nutricao', nome: 'Nutrição', ato: 'consulta', conselho: 'CRN', semMaterial: true, alergia: true,
    partes: [
      { id: 'texto', nome: 'Conversa' },
      { id: 'medidas', nome: 'Medidas', modulo: 'modelos_especialidade', fichas: ['antropometria'], largo: true },
      CONTAS,
      { id: 'ontem', nome: 'Comeu ontem', modulo: 'nutricao', largo: true },
      { id: 'plano', nome: 'Plano alimentar', modulo: 'nutricao', largo: true },
      { id: 'entrega', nome: 'Levar para casa', modulo: 'nutricao' },
      { ...CASA, nome: 'Diário e metas' },
      { ...FOTOS, nome: 'Fotos' },
    ],
    menu: ['agenda', 'atendimento', 'pacientes', 'plano', 'grupos', 'empresas', ...FIM],
  },
  veterinaria: {
    id: 'veterinaria', nome: 'Veterinária', ato: 'consulta', conselho: 'CRMV', alergia: true, receita: true,
    partes: [
      { id: 'texto', nome: 'Consulta' },
      { id: 'exame', nome: 'Exame e peso', modulo: 'modelos_especialidade', fichas: ['sinais_animal'] },
      IMAGENS,
      { id: 'vacinas', nome: 'Prevenção', modulo: 'vacinas' },
      { id: 'remedios', nome: 'Dose e receita', modulo: 'veterinaria', largo: true },
      { id: 'cirurgia', nome: 'Cirurgia', modulo: 'cirurgia_animal', largo: true },
      { id: 'internacao', nome: 'Internação', modulo: 'internacao' },
      CONTAS,
      { ...FOTOS, nome: 'Fotos' },
      CASA,
    ],
    menu: ['agenda', 'atendimento', 'pacientes', 'tutores', 'internacao', 'cirurgias', 'vacinas', 'receita', ...FIM],
    nomes: { vacinas: 'Prevenção' },
  },
  psicologia: {
    id: 'psicologia', nome: 'Psicologia', ato: 'sessão', conselho: 'CRP', semMaterial: true, cuidado: true,
    partes: [
      { id: 'texto', nome: 'Sessão' },
      { id: 'sigilosa', nome: 'Só você lê', modulo: 'nota_sigilosa' },
      { id: 'relacoes', nome: 'Relações', modulo: 'mapa_relacoes', largo: true },
      { id: 'escalas', nome: 'Escalas', modulo: 'modelos_especialidade', fichas: ['phq9', 'gad7'] },
      { id: 'cuidado', nome: 'Prescrição', largo: true },
      { ...CASA, nome: 'Entre sessões' },
      { id: 'tempo', nome: 'No tempo', largo: true },
      { ...TRATA, nome: 'Acompanhamento' },
    ],
    menu: ['agenda', 'atendimento', 'pacientes', 'tratamentos', 'prescricao', ...FIM], nomes: { atendimento: 'Sessões', tratamentos: 'Acompanhamentos' },
  },
  fisioterapia: {
    id: 'fisioterapia', nome: 'Fisioterapia', ato: 'sessão', conselho: 'CREFITO', corpo: true,
    partes: [{ id: 'texto', nome: 'Sessão' }, { id: 'exame', nome: 'Dor e movimento', modulo: 'modelos_especialidade', fichas: ['dor_e_movimento'] }, CONTAS, FOTOS, IMAGENS, CASA, TRATA],
    menu: DE_SESSAO, nomes: { atendimento: 'Sessões' },
  },
  fono: {
    id: 'fono', nome: 'Fonoaudiologia', ato: 'sessão', conselho: 'CREFONO', semMaterial: true,
    partes: [{ id: 'texto', nome: 'Sessão' }, { id: 'garganta', nome: 'Boca e garganta', modulo: 'boca_garganta', largo: true }, { id: 'exame', nome: 'Fala e deglutição', modulo: 'modelos_especialidade', fichas: ['fala_e_degluticao'] }, CASA, TRATA],
    menu: DE_SESSAO, nomes: { atendimento: 'Sessões' },
  },
  terapia_ocupacional: {
    id: 'terapia_ocupacional', nome: 'Terapia ocupacional', ato: 'sessão', conselho: 'CREFITO', semMaterial: true,
    partes: [{ id: 'texto', nome: 'Sessão' }, { id: 'exame', nome: 'Atividades do dia', modulo: 'modelos_especialidade', fichas: ['atividades_do_dia'] }, { id: 'comodos', nome: 'A casa', modulo: 'casa_comodos', largo: true }, CASA, TRATA],
    menu: DE_SESSAO, nomes: { atendimento: 'Sessões' },
  },
  estetica: {
    id: 'estetica', nome: 'Estética', ato: 'sessão', conselho: 'CRBM', alergia: true,
    partes: [
      { id: 'texto', nome: 'Sessão' },
      { id: 'mapa', nome: 'Mapa de aplicação', modulo: 'mapa_aplicacao', largo: true },
      { id: 'exame', nome: 'Pele', modulo: 'modelos_especialidade', fichas: ['pele'] },
      FOTOS,
      CASA,
      TRATA,
    ],
    menu: ['agenda', 'atendimento', 'pacientes', 'tratamentos', 'orcamentos', ...FIM], nomes: { atendimento: 'Sessões' },
  },
  podologia: {
    id: 'podologia', nome: 'Podologia', ato: 'sessão', alergia: true,
    partes: [{ id: 'texto', nome: 'Sessão' }, { id: 'exame', nome: 'Pé', modulo: 'modelos_especialidade', fichas: ['pe'] }, { id: 'pes', nome: 'Mapa do pé', modulo: 'mapa_pe', largo: true }, FOTOS, CASA, TRATA],
    menu: DE_SESSAO, nomes: { atendimento: 'Sessões' },
  },
};

/** Telas que são ferramenta de profissão: só existem onde alguma área que a pessoa vê usa. As outras são de todos. */
const DE_PROFISSAO = ['receita', 'prescricao', 'arcada', 'infusao', 'plano', 'internacao', 'vacinas', 'tutores', 'tratamentos', 'grupos', 'empresas', 'cirurgias'];
/** O que só existe porque há mais gente na casa. */
const DE_EQUIPE = ['interno', 'salas', 'repasses', 'equipe'];
const COMUNS = ['agenda', 'atendimento', 'pacientes'];

/**
 * O menu do dia de quem está na sessão. Quem atende vê o da própria profissão. A recepção e a gerência de uma casa com
 * várias veem o que todas usam primeiro e, depois, as ferramentas de cada uma, sem repetir.
 */
export function ordemDoMenu(areas: AreaId[], jeito: Jeito = 'equipe'): string[] {
  const s = areas.map((a) => SISTEMAS[a]);
  const cabe = (m: string): boolean => jeito === 'equipe' || !DE_EQUIPE.includes(m);
  if (s.length < 2) return (s[0] ?? SISTEMAS.medica).menu.filter(cabe);
  return [...new Set([...COMUNS, ...s.flatMap((x) => x.menu.filter((m) => !FIM.includes(m))), ...FIM])].filter(cabe);
}
export const ehDoSistema = (raiz: string, areas: AreaId[], jeito: Jeito = 'equipe'): boolean =>
  !(jeito === 'sozinho' && DE_EQUIPE.includes(raiz)) && !(raiz === 'estoque' && areas.length > 0 && areas.every((a) => SISTEMAS[a].semMaterial)) && (!DE_PROFISSAO.includes(raiz) || areas.some((a) => SISTEMAS[a].menu.includes(raiz)));
/** O nome só muda quando todas as áreas à vista concordam: numa casa mista vale o comum. */
export function nomeDaTela(raiz: string, areas: AreaId[]): string | undefined {
  const n = new Set(areas.map((a) => SISTEMAS[a].nomes?.[raiz]));
  return n.size === 1 ? [...n][0] : undefined;
}
