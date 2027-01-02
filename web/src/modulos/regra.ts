import { naFala, pal } from '../areas/palavras.svelte';
import { lista, plural, semAcento } from '../nucleo/texto';
import type { Cargo, Id, Modulo } from '../nucleo/tipos';

/** As mesmas regras do servidor, para a tela explicar antes de pedir. Quem decide é ele. */
export const GRUPOS: { v: string; t: string }[] = [
  { v: 'base', t: 'Essenciais' },
  { v: 'agenda', get t() { return pal.sozinho ? 'Agenda' : 'Agenda e recepção'; } },
  { v: 'atende', t: 'Atendimento' },
  { v: 'paciente', get t() { return pal.Um; } },
  { v: 'relacao', t: 'Relacionamento' },
  { v: 'dinheiro', t: 'Financeiro' },
  { v: 'equipe', t: 'Equipe e operação' },
  { v: 'seguro', t: 'Segurança e dados' },
  { v: 'espec', t: 'Especialidades' },
];
export const CARGOS: { v: Cargo; t: string }[] = [
  { v: 'Recepcao', t: 'Recepção' },
  { v: 'Profissional', t: 'Quem atende' },
  { v: 'Enfermagem', get t() { return pal.apoio; } },
  { v: 'Financeiro', t: 'Financeiro' },
  { v: 'Gerencia', t: 'Gerência' },
];
/** Quem ouve, paga e responde é o tutor. Quem tem histórico, é achado na busca e recebe o material é o animal. */
const DO_ANIMAL = new Set(['prontuario', 'busca_geral', 'esterilizacao', 'indicacao']);
/** O nome e a frase do módulo com as palavras da profissão. O que fala dos dois já nasce certo no servidor. */
export const daFala = (m: Modulo): Modulo => {
  if (m.id === 'veterinaria') return m;
  const q = DO_ANIMAL.has(m.id) ? 'um' : 'dono';
  return { ...m, nome: naFala(m.nome, q), texto: naFala(m.texto, q) };
};
/** Os que ligar e desligar muda alguma coisa. Chave que não faz nada não aparece: o resto fica de fora da lista. */
export const NO_AR = new Set(['agenda', 'prontuario', 'documentos', 'permissoes', 'alergia_interacao', 'busca_geral', 'faz_para_mim', 'assistente', 'ia_conversa', 'recados', 'estoque', 'consentimentos', 'repasses', 'pacotes', 'arcada_3d', 'infusao', 'ia_escrita', 'consulta_falada', 'ditado', 'ia_numeros', 'planos', 'novos_contatos', 'campanhas', 'levar_dados',
  'agendamento_online', 'pix_consulta', 'pix_automatico', 'encaixe_certo', 'painel_chamada', 'atraso_ao_vivo', 'atalhos', 'exames_no_tempo', 'retorno_no_prazo', 'rotinas', 'hora_do_lembrete', 'nota_fiscal', 'previsao_caixa', 'pasta_contador', 'margem', 'assinar_lote', 'certificado_nuvem', 'api',
  'modelos_especialidade', 'nutricao', 'veterinaria', 'internacao', 'vacinas', 'sessoes_fisio', 'nota_sigilosa', 'mapa_aplicacao',
  'cirurgia_animal',
  'fotos_comparadas',
  'mapa_pe',
  'boca_garganta',
  'casa_comodos',
  'calculos', 'imagens', 'telemedicina', 'ia_ligada',
  'vigilancia', 'papeis_em_dia', 'esterilizacao', 'para_casa', 'mapa_relacoes', 'grupos', 'empresas']);

export type Filtro = 'tudo' | 'ligados' | 'teste' | 'desligados' | 'breve' | 'usar';
export type Quem = 'todos' | 'cargo' | 'teste';
export interface Uso { estado: Modulo['estado']; cargos: Cargo[]; usuarios: Id[]; porcentagem: number }

export const breve = (m: Modulo): boolean => m.padrao === 'em_breve';
export const fixo = (m: Modulo): boolean => m.padrao === 'fixo';
export const escolhido = (m: Modulo): boolean => !breve(m) && m.estado !== 'desligado';
/** O plano da clínica não leva, ou a Silvea parou por um tempo. A escolha dela fica guardada. */
export const barrado = (m: Modulo): boolean => m.fora === 'plano' || m.fora === 'parado';
/** Só o que funciona hoje. O que ainda está sendo feito não aparece em lugar nenhum: ninguém compra promessa. */
export const aparece = (m: Modulo): boolean => !breve(m) && NO_AR.has(m.id) && m.fora !== 'ainda_nao';
export const acha = (v: Modulo[], id: string | null): Modulo | undefined => v.find((m) => m.id === id);

/** Do que ele precisa e está desligado, do mais fundo para o mais perto: é a ordem de ligar. */
export function faltam(v: Modulo[], m: Modulo): Modulo[] {
  const r: Modulo[] = [];
  for (let d = acha(v, m.depende); d && !r.includes(d); d = acha(v, d.depende)) if (!escolhido(d)) r.unshift(d);
  return r;
}
/** Quem para junto se este desligar. O servidor guarda a escolha deles e tudo volta ao religar. */
export function param(v: Modulo[], m: Modulo): Modulo[] {
  const r: Modulo[] = [];
  const desce = (x: Modulo): void => {
    for (const f of v) if (f.depende === x.id && escolhido(f) && !r.includes(f)) (r.push(f), desce(f));
  };
  desce(m);
  return r;
}
export const funciona = (v: Modulo[], m: Modulo): boolean => escolhido(m) && !faltam(v, m).length;

export function quemDe(m: Uso): Quem {
  return m.estado === 'teste' ? 'teste' : m.cargos.length ? 'cargo' : 'todos';
}
/** Troca de modo sem levar sobra do anterior: "todos" com um cargo esquecido não é todos. */
export function usoDe(q: Quem, m: Uso, eu: Id): Uso {
  if (q === 'todos') return { estado: 'ligado', cargos: [], usuarios: [], porcentagem: 100 };
  if (q === 'cargo') return { estado: 'ligado', cargos: m.cargos.length ? m.cargos : ['Recepcao'], usuarios: [], porcentagem: 100 };
  return { estado: 'teste', cargos: [], usuarios: m.usuarios.length ? m.usuarios : [eu], porcentagem: m.usuarios.length ? m.porcentagem : 0 };
}
export function dizQuem(m: Uso, nome: (id: Id) => string): string {
  const cargos = m.cargos.map((c) => CARGOS.find((x) => x.v === c)?.t ?? c);
  if (m.estado === 'teste') {
    const partes = [
      m.usuarios.length ? (m.usuarios.length <= 2 ? lista(m.usuarios.map(nome)) : `${m.usuarios.length} pessoas`) : '',
      m.porcentagem >= 100 ? 'todos' : m.porcentagem > 0 ? `${m.porcentagem}% da equipe` : '',
    ].filter(Boolean);
    return m.porcentagem >= 100 && !cargos.length ? 'Em teste, todos' : partes.length ? `Em teste, ${lista(partes)}` : 'Em teste, ninguém ainda';
  }
  return cargos.length ? (cargos.length > 2 ? `${cargos.length} cargos` : lista(cargos)) : 'Todos';
}
export function filtra(v: Modulo[], grupo: string, filtro: Filtro, busca: string): Modulo[] {
  const b = semAcento(busca.trim());
  const passa: Record<Filtro, (m: Modulo) => boolean> = {
    tudo: () => true,
    ligados: escolhido,
    teste: (m) => escolhido(m) && m.estado === 'teste',
    desligados: (m) => !escolhido(m) && !breve(m),
    breve,
    usar: (m) => !breve(m),
  };
  return v.filter((m) => passa[filtro](m) && (b ? semAcento(`${m.nome} ${m.texto}`).includes(b) : filtro !== 'tudo' || m.grupo === grupo));
}
export function resumo(v: Modulo[]): string {
  const l = v.filter(escolhido);
  const t = l.filter((m) => m.estado === 'teste').length;
  return `${plural(l.length, 'ligado', 'ligados')}${t ? `, ${t} em teste` : ''}. Desligar esconde, nunca apaga.`;
}
