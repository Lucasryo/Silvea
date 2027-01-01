import { pal } from '../areas/palavras.svelte';
import type { OrcamentoCurto } from '../dinheiro/tipos';
import { NOME } from '../agenda/grade';
import type { Centavos, Compromisso, Dia, DocumentoCurto, Id, Instante, PassoDaLinha, Situacao } from '../nucleo/tipos';
import { semTitulos } from './diz';
import { dizValor, type Anexo, type Exame } from './exames';

/** Tudo que aconteceu com uma pessoa, na mesma língua, venha de onde vier. */
export type TipoEvento = 'consulta' | 'horario' | 'receita' | 'documento' | 'exame' | 'arquivo' | 'orcamento' | 'dinheiro' | 'mensagem' | 'infusao';
export type Tom = 'feito' | 'atencao' | 'critico' | 'cor' | '';
export interface Evento {
  /** Tipo e id juntos: o mesmo id nunca repete na tela. */
  chave: string;
  tipo: TipoEvento;
  id: Id;
  dia: Dia;
  /** Para a ordem dentro do dia. */
  quando: Instante;
  titulo: string;
  texto: string;
  /** Quem fez, como veio. A cor da pasta sai daqui. */
  quem: string | null;
  prof: Id | null;
  etiqueta?: { t: string; tom: Tom } | undefined;
  /** Horário que ainda vai acontecer: nem cancelado, nem atendido, nem faltou. */
  vem?: boolean | undefined;
  valor?: Centavos | undefined;
  /** Veio do sistema antigo. */
  trazido?: boolean;
  /** A receita é uma prescrição da psicologia: abre em outra tela. */
  cuidado?: boolean;
}
/** O que `GET /pacientes/{id}/movimentos` devolve: horário, dinheiro e mensagem de qualquer data. */
export interface Movimento { tipo: 'horario' | 'dinheiro' | 'mensagem'; id: Id; quando: Instante; titulo: string; texto: string | null; situacao: string; valor: Centavos | null; por: string | null }

export type Aba = '' | 'consultas' | 'receitas' | 'exames' | 'imagens' | 'documentos' | 'dinheiro' | 'mensagens' | 'cadastro';
export const DA_ABA: Record<Exclude<Aba, '' | 'cadastro' | 'imagens'>, TipoEvento[]> = {
  consultas: ['consulta', 'horario', 'infusao'],
  receitas: ['receita'],
  exames: ['exame'],
  documentos: ['documento', 'arquivo'],
  dinheiro: ['orcamento', 'dinheiro'],
  mensagens: ['mensagem'],
};

const TRAZIDO: Record<string, string> = { evolucao: 'Evolução', anotacao: 'Registro', remedio: 'Remédio em uso', horario: 'Horário de antes' };
type DiaDe = (q: Instante) => Dia;
const TOM: Partial<Record<Situacao, Tom>> = { faltou: 'atencao', cancelado: '', confirmado: '', chegou: 'cor', atendimento: 'cor' };
const dePe = (s: string): boolean => s === 'marcado' || s === 'confirmado';
/** O próximo horário da pessoa. Consulta encerrada antes da hora marcada já foi. */
export const proximoHorario = (l: Evento[], agora: number): Evento | undefined => l.filter((e) => e.vem && Date.parse(e.quando) > agora).sort((a, b) => Date.parse(a.quando) - Date.parse(b.quando))[0];
/** Atendido é o esperado: só leva etiqueta o que foge disso. */
const doHorario = (s: Situacao): Evento['etiqueta'] => (s === 'finalizado' ? undefined : { t: NOME[s], tom: TOM[s] ?? '' });

export function daLinha(l: PassoDaLinha[], dia: DiaDe): Evento[] {
  return l.map((p) => {
    if (p.tipo === 'trazido') return { chave: `trazido:${p.id}`, tipo: 'consulta', id: p.id, dia: dia(p.quando), quando: p.quando, titulo: p.titulo ?? TRAZIDO[p.situacao] ?? 'Registro', texto: p.resumo ?? '', quem: p.profissional, prof: null, trazido: true, etiqueta: { t: 'do sistema antigo', tom: '' } };
    const consulta = p.tipo === 'atendimento';
    const cancelada = p.situacao === 'cancelada';
    return {
      chave: `${p.tipo}:${p.id}`,
      tipo: consulta ? 'consulta' : 'receita',
      id: p.id,
      dia: dia(p.quando),
      quando: p.quando,
      titulo: consulta ? pal.Ato : p.tipo === 'prescricao' ? 'Prescrição' : 'Receita',
      texto: consulta ? semTitulos(p.resumo) || 'Sem texto ainda' : (p.resumo ?? ''),
      quem: p.profissional,
      ...(p.tipo === 'prescricao' && { cuidado: true }),
      prof: null,
      etiqueta: p.situacao === 'aberto' ? { t: 'aberta', tom: 'atencao' } : p.situacao === 'rascunho' ? { t: 'rascunho', tom: 'atencao' } : cancelada ? { t: 'cancelada', tom: '' } : undefined,
    };
  });
}
export const dosPapeis = (l: DocumentoCurto[], dia: DiaDe): Evento[] =>
  l.map((d) => ({ chave: `documento:${d.id}`, tipo: 'documento', id: d.id, dia: dia(d.quando), quando: d.quando, titulo: d.titulo, texto: '', quem: d.por, prof: null, etiqueta: d.situacao === 'rascunho' ? { t: 'rascunho', tom: 'atencao' } : d.situacao === 'cancelado' ? { t: 'cancelado', tom: '' } : undefined }));

/** O que `GET /infusoes?paciente_id` devolve de cada folha. */
export interface FolhaCurta { id: Id; situacao: 'rascunho' | 'assinada' | 'em_curso' | 'encerrada' | 'suspensa'; indicacao: string; medicamentos: string[]; profissional: string; criada_em: Instante; assinada_em: Instante | null; encerrada_em: Instante | null }
const INFUSAO: Record<string, Evento['etiqueta']> = { rascunho: { t: 'rascunho', tom: 'atencao' }, assinada: { t: 'por fazer', tom: 'atencao' }, em_curso: { t: 'na sala', tom: 'cor' }, suspensa: { t: 'suspensa', tom: 'critico' } };
/** A folha de infusão fica na história: encerrada, ela sai da sala, e é por aqui que se acha de novo. */
export const dasInfusoes = (l: FolhaCurta[], dia: DiaDe): Evento[] =>
  l.map((f) => {
    const quando = f.encerrada_em ?? f.assinada_em ?? f.criada_em;
    return { chave: `infusao:${f.id}`, tipo: 'infusao', id: f.id, dia: dia(quando), quando, titulo: 'Infusão', texto: [f.medicamentos.join(', '), f.indicacao].filter(Boolean).join('. '), quem: f.profissional, prof: null, etiqueta: INFUSAO[f.situacao] };
  });

export const dosExames = (l: Exame[]): Evento[] =>
  l.filter((x) => !x.retirado_em).map((x) => {
    const fora = x.itens.filter((i) => i.fora === 'acima' || i.fora === 'abaixo');
    const diz = (i: Exame['itens'][number]): string => `${i.nome} ${dizValor(i)}${i.unidade ? ` ${i.unidade}` : ''}`;
    const mostra = fora.length ? fora : x.itens;
    return {
      chave: `exame:${x.id}`,
      tipo: 'exame',
      id: x.id,
      dia: x.feito_em,
      quando: x.registrado_em,
      titulo: x.nome,
      texto: mostra.slice(0, 3).map(diz).join(', ') + (mostra.length > 3 ? ` e mais ${mostra.length - 3}` : ''),
      quem: x.laboratorio,
      prof: null,
      etiqueta: fora.length ? { t: `${fora.length} fora da faixa`, tom: 'atencao' } : undefined,
    };
  });

const ARQUIVO: Record<Anexo['tipo'], string> = { exame: 'Exame em arquivo', laudo: 'Laudo', foto: 'Foto', documento: 'Documento em arquivo' };
export const dosArquivos = (l: Anexo[], dia: DiaDe): Evento[] =>
  l.filter((a) => !a.excluido_em).map((a) => ({ chave: `arquivo:${a.id}`, tipo: 'arquivo', id: a.id, dia: a.feito_em ?? dia(a.enviado_em), quando: a.enviado_em, titulo: a.titulo, texto: ARQUIVO[a.tipo], quem: a.enviado_por_nome, prof: null }));

const ORCAMENTO: Record<OrcamentoCurto['situacao'], Evento['etiqueta']> = { rascunho: { t: 'rascunho', tom: '' }, enviado: { t: 'sem resposta', tom: 'atencao' }, fechado: { t: 'fechou', tom: 'feito' }, recusado: { t: 'não quis', tom: '' }, cancelado: { t: 'desfeito', tom: '' } };
export const dosOrcamentos = (l: OrcamentoCurto[], dia: DiaDe): Evento[] =>
  l.map((o) => ({ chave: `orcamento:${o.id}`, tipo: 'orcamento', id: o.id, dia: dia(o.enviado_em ?? o.criado_em), quando: o.enviado_em ?? o.criado_em, titulo: o.titulo, texto: `Orçamento${o.parcelas > 1 ? ` em ${o.parcelas} vezes` : ''}`, quem: null, prof: o.profissional_id, valor: o.situacao === 'cancelado' ? undefined : o.a_pagar, etiqueta: ORCAMENTO[o.situacao] }));

export const dosHorarios = (l: Compromisso[], dia: DiaDe, tipo: (id: Id) => string): Evento[] =>
  l.map((c) => ({ chave: `horario:${c.id}`, tipo: 'horario', id: c.id, dia: dia(c.inicio), quando: c.inicio, titulo: tipo(c.tipo_id) || 'Horário', texto: c.nota ?? '', quem: null, prof: c.profissional_id, etiqueta: doHorario(c.situacao), vem: dePe(c.situacao) }));

const DINHEIRO: Record<string, Evento['etiqueta']> = { previsto: { t: 'a receber', tom: 'atencao' }, cancelado: { t: 'cancelado', tom: '' }, estornado: { t: 'estornado', tom: '' } };
const MENSAGEM: Record<string, Evento['etiqueta']> = { pronta: { t: 'espera aprovação', tom: 'atencao' }, aprovada: { t: 'por enviar', tom: 'atencao' }, cancelada: { t: 'cancelada', tom: '' } };
export const dosMovimentos = (l: Movimento[], dia: DiaDe): Evento[] =>
  l.map((m) => ({
    chave: `${m.tipo}:${m.id}`,
    tipo: m.tipo,
    id: m.id,
    dia: dia(m.quando),
    quando: m.quando,
    titulo: m.titulo,
    texto: m.texto ?? '',
    quem: m.por,
    prof: null,
    valor: m.valor ?? undefined,
    ...(m.tipo === 'horario' && { vem: dePe(m.situacao) }),
    etiqueta: m.tipo === 'horario' ? doHorario(m.situacao as Situacao) : m.tipo === 'dinheiro' ? DINHEIRO[m.situacao] : MENSAGEM[m.situacao],
  }));

/** De onde os eventos vêm. `mais` diz que há outros mais antigos no servidor. */
export interface Fonte { eventos: Evento[]; mais: boolean }

/**
 * Junta tudo num rio só, do mais novo ao mais antigo. Uma fonte que ainda tem página por buscar não pode deixar buraco:
 * abaixo do último dia que ela trouxe, nada aparece até a próxima página chegar.
 */
export function junta(fontes: Fonte[]): Evento[] {
  const vistos = new Map<string, Evento>();
  let corte = '';
  for (const f of fontes) {
    for (const e of f.eventos) vistos.set(e.chave, e);
    const ultimo = f.eventos.reduce((a, e) => (!a || e.dia < a ? e.dia : a), '');
    if (f.mais && ultimo > corte) corte = ultimo;
  }
  const l = [...vistos.values()].filter((e) => e.dia >= corte);
  // Quem abriu a consulta já vê que a pessoa veio: o horário dela não conta a mesma coisa de novo.
  const veio = new Set(l.filter((e) => e.tipo === 'consulta').map((e) => `${e.dia}|${e.prof ?? e.quem}`));
  return l
    .filter((e) => e.tipo !== 'horario' || (e.etiqueta && e.etiqueta.t !== NOME.atendimento) || !veio.has(`${e.dia}|${e.prof ?? e.quem}`))
    .sort((a, b) => (a.dia === b.dia ? (a.quando < b.quando ? 1 : a.quando > b.quando ? -1 : 0) : a.dia < b.dia ? 1 : -1));
}

export interface DoDia { dia: Dia; itens: Evento[] }
export function porDia(l: Evento[]): DoDia[] {
  const r: DoDia[] = [];
  for (const e of l) {
    const u = r[r.length - 1];
    if (u?.dia === e.dia) u.itens.push(e);
    else r.push({ dia: e.dia, itens: [e] });
  }
  return r;
}

/** O que é novo para quem abriu: o que os outros escreveram no prontuário depois da última consulta desta pessoa, antes de hoje. */
export function desdeAUltima(l: Evento[], eu: { id: Id; nomes: string[] } | null, hoje: Dia): { ultima: Evento | null; novos: Set<string> } {
  const minha = (e: Evento): boolean => Boolean(eu && (e.prof === eu.id || (e.quem && eu.nomes.includes(e.quem))));
  const ultima = l.find((e) => e.tipo === 'consulta' && e.dia < hoje && minha(e)) ?? null;
  const conta: TipoEvento[] = ['consulta', 'receita', 'documento', 'exame', 'arquivo', 'infusao'];
  return { ultima, novos: new Set(ultima ? l.filter((e) => conta.includes(e.tipo) && e.dia > ultima.dia && !minha(e)).map((e) => e.chave) : []) };
}

