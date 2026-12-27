import { diaCurto, diaDaSemana, diaFalado, duracao, horaDe, partes, SEMANA } from '../nucleo/tempo';
import { lista as junta, plural, primeiro } from '../nucleo/texto';
import type { Compromisso, Dia, Espera, Id, Instante, Periodo, Profissional } from '../nucleo/tipos';
import { espera, sobe, type Faixa } from './grade';

export const PERIODOS: { v: Periodo; t: string }[] = [{ v: 'manha', t: 'de manhã' }, { v: 'tarde', t: 'de tarde' }, { v: 'noite', t: 'de noite' }];
export const periodoDe = (min: number): Periodo => (min < 720 ? 'manha' : min < 1080 ? 'tarde' : 'noite');
const ORDEM = [1, 2, 3, 4, 5, 6, 0];
/** "terça e quinta, de tarde, com 2 h de aviso". Vazio quando a pessoa pode a qualquer hora. */
export function falaQuando(e: Pick<Espera, 'dias' | 'periodos' | 'aviso_min'>): string {
  const dias = e.dias?.length ? junta(ORDEM.filter((d) => e.dias!.includes(d)).map((d) => SEMANA[d]!)) : '';
  const partesDoDia = e.periodos?.length ? junta(PERIODOS.filter((p) => e.periodos!.includes(p.v)).map((p) => p.t)) : '';
  return [dias, partesDoDia, e.aviso_min ? `com ${duracaoLonga(e.aviso_min)} de aviso` : ''].filter(Boolean).join(', ');
}
const duracaoLonga = (min: number): string => (min >= 1440 ? plural(Math.round(min / 1440), 'dia', 'dias') : duracao(min));

/** O dia do buraco, o de hoje e o minuto de agora: é o que falta para saber quanto aviso dá para dar. */
export interface Quando { dia: Dia; hoje: Dia; agora: number }
/**
 * O primeiro começo que serve a quem espera dentro de um pedaço livre: o dia e a parte do dia que a pessoa pediu, o
 * aviso de que precisa e o tempo do serviço. Nulo é não serve. A lista de Cabe alguém e a vaga que abriu usam esta conta.
 */
export function comecoPara(e: Pick<Espera, 'dias' | 'periodos' | 'aviso_min'>, f: Faixa, dura: number, q: Quando): number | null {
  if (e.dias?.length && !e.dias.includes(diaDaSemana(q.dia))) return null;
  const ate = (Date.parse(q.dia) - Date.parse(q.hoje)) / 60_000 - q.agora;
  for (let m = f.de; m + dura <= f.ate; m = sobe(m + 1)) {
    if (ate + m >= (e.aviso_min ?? 0) && (!e.periodos?.length || e.periodos.includes(periodoDe(m)))) return m;
  }
  return null;
}
/** A preferência escrita à mão que fala de outra parte do dia: a pessoa continua na lista, mas depois. */
const contra = (e: Espera, m: number): number => Number(/manh/i.test(e.preferencia ?? '') ? m >= 720 : /tarde/i.test(e.preferencia ?? '') ? m < 720 : /noite/i.test(e.preferencia ?? '') && m < 1080);
const naVez = (m: number) => (a: Espera, b: Espera): number => contra(a, m) - contra(b, m) || a.criado_em.localeCompare(b.criado_em);

/**
 * Quem da espera cabe num pedaço livre de alguém, separado pela hora em que cada um pode começar. `fora` é quem já vem
 * neste dia.
 */
export function quemEspera(prof: Profissional, f: Faixa, esperam: Espera[], fora: Set<Id>, q: Quando): { min: number; quem: Espera[] }[] {
  const por = new Map<number, Espera[]>();
  for (const e of esperam) {
    const dura = prof.tipos.find((t) => t.id === e.tipo_id)?.duracao_min;
    if (!dura || (e.profissional_id && e.profissional_id !== prof.id) || fora.has(e.paciente.id)) continue;
    const m = comecoPara(e, f, dura, q);
    if (m !== null) por.set(m, [...(por.get(m) ?? []), e]);
  }
  return [...por].sort(([a], [b]) => a - b).map(([m, quem]) => ({ min: m, quem: quem.sort(naVez(m)) }));
}
/** "Rosa e Bruno", e quantos mais. */
export const nomesDe = (quem: Espera[], nome: (n: string) => string = (n) => n): string => {
  const n = quem.slice(0, 2).map((e) => nome(e.paciente.nome));
  return quem.length > 2 ? `${n.join(', ')} e mais ${quem.length - 2}` : junta(n);
};

/** Um horário que acabou de abrir porque alguém saiu dele. */
export interface Vaga { inicio: Instante; fim: Instante; profissional_id: Id; sala_id: Id | null; de: Id; /** Quantos minutos seguem livres a partir do começo, quando é mais do que quem saiu ocupava. */ livre_min?: number }
export interface Cabe { id: Id; paciente: { id: Id; nome: string }; tipo_id: Id; minutos: number; porque: string; pede: string | null; espera?: Espera; vem?: Compromisso }

const DIA = 86_400_000;
const min = (a: Instante, b: Instante): number => Math.round((Date.parse(b) - Date.parse(a)) / 60_000);

/**
 * Quem pode ficar com a vaga: primeiro quem está na lista de espera, depois quem vem só mais tarde com a mesma
 * pessoa e ganharia dias. Só soma e compara: ninguém é marcado sem dizer que sim.
 */
export function quemCabe(v: Vaga, esperam: Espera[], marcados: Compromisso[], prof: Profissional | undefined, hoje: Dia, fuso: string, agora = 0): Cabe[] {
  const cabe = Math.max(min(v.inicio, v.fim), v.livre_min ?? 0);
  const dia = partes(v.inicio, fuso).dia;
  const dura = (t: Id): number => prof?.tipos.find((x) => x.id === t)?.duracao_min ?? Infinity;
  // Quem já vem neste dia, ou acabou de sair desta vaga, não é candidato.
  const fora = new Set(marcados.filter((c) => c.id === v.de || (c.situacao !== 'cancelado' && partes(c.inicio, fuso).dia === dia)).map((c) => c.paciente.id));
  const lista: Cabe[] = [];
  const poe = (x: Cabe): void => {
    if (fora.has(x.paciente.id)) return;
    fora.add(x.paciente.id);
    lista.push(x);
  };
  const h = partes(v.inicio, fuso).min;
  const q: Quando = agora ? { dia, hoje: partes(agora, fuso).dia, agora: partes(agora, fuso).min } : { dia, hoje, agora: -Infinity };
  for (const e of [...esperam].sort(naVez(h))) {
    if ((e.profissional_id && e.profissional_id !== v.profissional_id) || comecoPara(e, { de: h, ate: h + cabe }, dura(e.tipo_id), q) !== h) continue;
    poe({ id: e.id, paciente: e.paciente, tipo_id: e.tipo_id, minutos: dura(e.tipo_id), porque: `Na espera desde ${diaFalado(partes(e.criado_em, fuso).dia, hoje)}`, pede: [falaQuando(e), e.preferencia].filter(Boolean).join('. ') || null, espera: e });
  }
  const depois = marcados.filter((c) => c.profissional_id === v.profissional_id && espera(c) && Date.parse(c.inicio) - Date.parse(v.inicio) >= 2 * DIA && min(c.inicio, c.fim) <= cabe);
  for (const c of depois.sort((a, b) => b.inicio.localeCompare(a.inicio))) {
    const dias = Math.round((Date.parse(`${partes(c.inicio, fuso).dia}T12:00Z`) - Date.parse(`${dia}T12:00Z`)) / DIA);
    poe({ id: c.id, paciente: c.paciente, tipo_id: c.tipo_id, minutos: min(c.inicio, c.fim), porque: `Vem em ${diaCurto(partes(c.inicio, fuso).dia)}. Adianta ${plural(dias, 'dia', 'dias')}`, pede: null, vem: c });
  }
  return lista;
}

/** O convite, pronto para a pessoa ler e mandar. */
export const convite = (nome: string, v: Vaga, curto: string, clinica: string, hoje: Dia, fuso: string): string =>
  `Oi, ${primeiro(nome)}! Aqui é da ${clinica}. Abriu um horário ${diaFalado(partes(v.inicio, fuso).dia, hoje)} às ${horaDe(v.inicio, fuso)} com ${curto}. Quer ficar com ele? Me responda aqui que eu já separo.`;

/** O pedido de confirmação, pronto para ler e mandar. O endereço confirma, desmarca, adianta as perguntas e avisa a chegada. */
export const pedido = (c: Pick<Compromisso, 'paciente' | 'inicio'>, curto: string, clinica: string, url: string, hoje: string, fuso: string, video = false): string =>
  `Oi, ${primeiro(c.paciente.nome)}! Aqui é da ${clinica}. Você tem horário ${diaFalado(partes(c.inicio, fuso).dia, hoje)} às ${horaDe(c.inicio, fuso)}${curto ? ` com ${curto}` : ''}. ${video ? `É por vídeo, por este mesmo endereço, sem instalar nada. Você pode? Responda por aqui: ${url}` : `Você vem? Responda por aqui: ${url}`}`;

/**
 * Três horários para quem não pôde vir, em dias diferentes: os mais próximos, cada um na hora mais parecida com a que
 * a pessoa tinha escolhido.
 */
export function tresPerto<T extends { inicio: Instante }>(livres: T[], era: Instante, fuso: string): T[] {
  const quer = partes(era, fuso).min;
  const longe = (x: T): number => Math.abs(partes(x.inicio, fuso).min - quer);
  const porDia = new Map<Dia, T>();
  for (const x of livres) {
    const { dia } = partes(x.inicio, fuso);
    const ja = porDia.get(dia);
    if (!ja || longe(x) < longe(ja)) porDia.set(dia, x);
  }
  const dias = [...porDia.values()];
  const perto = dias.filter((x) => longe(x) <= 120);
  return [...perto, ...dias.filter((x) => !perto.includes(x))].slice(0, 3).sort((a, b) => a.inicio.localeCompare(b.inicio));
}

/** A mensagem para quem não veio. Sem cobrança: oferece outro horário e pronto. */
export function recadoDaFalta(nome: string, era: Instante, livres: { inicio: Instante }[], curto: string, clinica: string, hoje: Dia, fuso: string): string {
  const quando = (i: Instante): string => `${diaFalado(partes(i, fuso).dia, hoje)} às ${horaDe(i, fuso)}`;
  const ops = livres.map((x) => quando(x.inicio));
  const oferta = ops.length > 1 ? `Tenho ${ops.slice(0, -1).join(', ')} ou ${ops.at(-1)}${curto ? `, com ${curto}` : ''}. Qual fica melhor para você?` : ops.length ? `Tenho ${ops[0]}${curto ? `, com ${curto}` : ''}. Fica bom para você?` : 'Me diga um dia bom para você que eu procuro um horário.';
  return `Oi, ${primeiro(nome)}! Aqui é da ${clinica}. Sentimos sua falta ${quando(era)}. Quer marcar outro horário? ${oferta}`;
}
