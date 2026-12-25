import { nomeDaTela, ordemDoMenu, SISTEMAS, type Jeito, type Parte } from '../areas/sistemas';
import type { AreaId } from '../areas/tipos';
import { lista } from '../nucleo/texto';

/** O tipo de sistema de cada clínica, dito para quem vende. O que cada um tem vem de `areas/sistemas.ts`. */
export const TIPOS = Object.keys(SISTEMAS) as AreaId[];
/** O nome comum de cada tela. `nucleo/telas.ts` traz a sessão da clínica junto, e o painel não tem uma: o teste confere os dois. */
export const TELA: Record<string, string> = {
  agenda: 'Agenda', atendimento: 'Atendimento', pacientes: 'Pacientes', contatos: 'Contatos', interno: 'Recados', receita: 'Receitas', prescricao: 'Prescrições', documentos: 'Documentos', arcada: 'Arcada', infusao: 'Infusão',
  plano: 'Planos alimentares', internacao: 'Internação', vacinas: 'Vacinas', tutores: 'Tutores', tratamentos: 'Tratamentos', orcamentos: 'Orçamentos',
  grupos: 'Grupos', empresas: 'Empresas', cirurgias: 'Cirurgias',
};
/** Os recursos que uma área liga, pelo nome curto. */
const RECURSO: Record<string, string> = {
  arcada_3d: 'Boca em 3D', nutricao: 'Plano alimentar', veterinaria: 'Dose pelo peso', internacao: 'Internação', vacinas: 'Vacinas', sessoes_fisio: 'Sessões contadas', nota_sigilosa: 'Anotação só do autor', mapa_aplicacao: 'Mapa de aplicação', modelos_especialidade: 'Fichas da profissão',
  calculos: 'Contas da consulta', para_casa: 'Para casa', imagens: 'Exames de imagem', mapa_relacoes: 'Mapa das relações', cirurgia_animal: 'Cirurgia', fotos_comparadas: 'Antes e depois', mapa_pe: 'Mapa do pé', boca_garganta: 'Boca e garganta', casa_comodos: 'A casa por cômodos', grupos: 'Grupos', empresas: 'Empresas',
};
export const recursos = (ids: string[]): string => lista(ids.map((m) => RECURSO[m] ?? m.replaceAll('_', ' ')));

const minusculo = (t: string): string => t.charAt(0).toLowerCase() + t.slice(1);
/** "Odontologia e psicologia". A primeira é a principal. */
export const nomeDoTipo = (areas: AreaId[]): string => lista(areas.map((a, i) => (i ? minusculo(SISTEMAS[a].nome) : SISTEMAS[a].nome)));
export const JEITO: Record<Jeito, { t: string; faz: string }> = {
  sozinho: { t: 'Sozinha, sem recepção', faz: 'Sem recados, salas nem equipe no menu.' },
  equipe: { t: 'Com equipe', faz: 'Recepção, recados e salas entram no menu.' },
};
/** Nutrição e psicologia costumam ser uma pessoa só. É sugestão: quem vende troca. */
export const jeitoDe = (principal: AreaId | undefined): Jeito => (principal === 'nutricao' || principal === 'psicologia' ? 'sozinho' : 'equipe');

export interface Item { raiz: string; nome: string }
/** O que só abre para quem lê prontuário ou prescreve, e o que é do balcão. */
const DE_QUEM_ATENDE = ['atendimento', 'receita', 'prescricao', 'arcada', 'plano', 'internacao', 'cirurgias', 'infusao'];
const DO_BALCAO = ['contatos', 'orcamentos'];
/** Infusão e contas são opcionais e nascem desligadas: só entram na conta de quem já usa. */
const cabe = (raiz: string, usa: string[]): boolean => !['infusao', 'calculos'].includes(raiz) || usa.includes(raiz);
const nomeia = (raiz: string, areas: AreaId[]): string => nomeDaTela(raiz, areas) ?? (raiz === 'pacientes' && areas[0] === 'veterinaria' ? 'Animais' : TELA[raiz] ?? raiz);
/** O menu do dia: quem atende vê o da própria profissão; o balcão vê o de todas, sem o que é de prontuário. Quem trabalha sozinha faz os dois papéis. */
export function menuDe(areas: AreaId[], balcao: boolean, jeito: Jeito, usa: string[] = []): Item[] {
  const some = jeito === 'sozinho' ? [] : balcao ? DE_QUEM_ATENDE : DO_BALCAO;
  return ordemDoMenu(areas, jeito).filter((r) => cabe(r, usa) && !some.includes(r)).map((raiz) => ({ raiz, nome: nomeia(raiz, areas) }));
}
/** O que a consulta tem dentro, sem o que o plano não leva. */
export const partesDe = (a: AreaId, fora: string[] = [], usa: string[] = []): Parte[] => SISTEMAS[a].partes.filter((p) => !p.modulo || (!fora.includes(p.modulo) && cabe(p.modulo, usa)));

export interface Tipo { ids: AreaId[]; jeito: Jeito }
export interface Troca { entram: string[]; saem: string[]; palavras: string[] }
/** O que muda para a clínica quando o tipo muda, para ler antes de confirmar. */
export function oQueMuda(de: Tipo, para: Tipo, usa: string[] = [], fora: string[] = []): Troca {
  // O que toda clínica tem não entra nem sai: só as telas de profissão, as partes da consulta e o que é de equipe.
  const comuns = new Set(['agenda', 'atendimento', 'pacientes', 'documentos', 'contatos', 'interno', 'orcamentos']);
  const tem = (t: Tipo, semFora: string[]): Set<string> => new Set([...t.ids.flatMap((a) => [
    ...SISTEMAS[a].menu.filter((r) => !comuns.has(r) && cabe(r, usa)).map((r) => nomeia(r, [a])),
    ...partesDe(a, semFora, usa).slice(1).map((p) => p.nome),
  ]), ...(t.jeito === 'equipe' ? ['Recados', 'Salas', 'Repasses', 'Equipe'] : [])]);
  const [antes, depois] = [tem(de, []), tem(para, fora)];
  const palavras: string[] = [];
  const [x, y] = [SISTEMAS[de.ids[0]!], SISTEMAS[para.ids[0]!]];
  const bicho = (s: typeof x): boolean => s.id === 'veterinaria';
  if (bicho(x) !== bicho(y)) palavras.push(bicho(y) ? 'paciente vira animal' : 'animal vira paciente');
  if (x.ato !== y.ato) palavras.push(`${x.ato} vira ${y.ato}`);
  return { entram: [...depois].filter((t) => !antes.has(t)), saem: [...antes].filter((t) => !depois.has(t)), palavras };
}
