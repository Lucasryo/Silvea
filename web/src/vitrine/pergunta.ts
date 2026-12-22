/** As respostas da vitrine saem do dia da própria página: a pergunta é lida pela mesma regra do sistema. */
import { hora } from '../nucleo/tempo';
import { reais } from '../nucleo/dinheiro';
import { plural, semAcento } from '../nucleo/texto';
import { entende } from '../pergunta/entende';
import { EQUIPE, HORARIOS, type Horario, type Quem } from './regra';

export const PERGUNTAS = ['Quanto entrou hoje?', 'Quem falta confirmar amanhã?', 'Próximo horário livre da Marina'];
export interface Amanha { id: string; nome: string; prof: string; de: number }
export const AMANHA: Amanha[] = [
  { id: 'igor', nome: 'Igor Matos', prof: 'marina', de: 510 },
  { id: 'helena', nome: 'Helena Prado', prof: 'davi', de: 570 },
  { id: 'rui', nome: 'Rui Sampaio', prof: 'lia', de: 840 },
];
/** O que já entrou no caixa antes da Nair. */
export const CAIXA = [{ q: 'Joana Tavares', d: 'Consulta', f: 'Débito', v: 32_000 }, { q: 'Rosa Amaral', d: 'Retorno', f: 'Convênio', v: 0 }, { q: 'Pedro Vidal', d: 'Procedimento', f: 'Crédito', v: 54_000 }];

export interface Dia { horarios: Horario[]; minuto: number; pago: string | null; confirmados: string[] }
export interface LinhaR { id: string; nome: string; sub: string; valor?: string; confirma?: string }
export interface Resposta { frase: string; sub: string; linhas: LinhaR[] }
const curto = (q: Quem): string => q.nome.split(' ').slice(0, 2).join(' ');

/** Os vãos de meia hora ou mais, das 8 às 12 e das 13 às 18. */
export function vaos(v: Horario[], prof: string): [number, number][] {
  const r: [number, number][] = [];
  for (const [de, ate] of [[480, 720], [780, 1080]] as const) {
    let livre: number = de;
    for (const h of v.filter((x) => x.prof === prof && x.de < ate && x.de + x.dura > de).sort((a, b) => a.de - b.de)) {
      if (h.de - livre >= 30) r.push([livre, h.de]);
      livre = Math.max(livre, h.de + h.dura);
    }
    if (ate - livre >= 30) r.push([livre, ate]);
  }
  return r;
}

export function responde(texto: string, d: Dia): Resposta | null {
  const p = entende(texto, '2026-12-21');
  if (!p) return null;
  const quem = p.quem ? EQUIPE.find((q) => semAcento(q.nome).split(' ').some((n) => n.startsWith(p.quem))) : undefined;
  const nome = (id: string): string => curto(EQUIPE.find((q) => q.id === id)!);
  if (p.tema === 'entrou' && p.quando.diz === 'hoje') {
    const l = [...(d.pago ? [{ q: 'Nair Coelho', d: 'Consulta', f: d.pago, v: 32_000 }] : []), ...CAIXA].filter((x) => x.v);
    return {
      frase: `Entraram ${reais(l.reduce((s, x) => s + x.v, 0))} hoje.`,
      sub: d.pago ? `De ${plural(l.length, 'pessoa', 'pessoas')}, Nair já na conta.` : `De ${plural(l.length, 'pessoa', 'pessoas')}. Nair ainda não pagou os R$ 320 dela.`,
      linhas: l.map((x) => ({ id: x.q, nome: x.q, sub: `${x.d}, ${x.f.toLowerCase()}`, valor: reais(x.v) })),
    };
  }
  if (p.tema === 'confirmar') {
    const v = AMANHA.filter((x) => !d.confirmados.includes(x.id) && (!quem || x.prof === quem.id));
    return {
      frase: v.length ? `${v.length === 1 ? '1 pessoa ainda não confirmou' : `${v.length} pessoas ainda não confirmaram`} amanhã.` : 'Todo mundo confirmou amanhã.',
      sub: v.length ? 'Falou com alguém? Toque em Confirmou.' : '',
      linhas: v.map((x) => ({ id: x.id, nome: x.nome, sub: `${hora(x.de)}, ${nome(x.prof)}`, confirma: x.id })),
    };
  }
  if (p.tema === 'livre') {
    const gente = quem ? [quem] : EQUIPE;
    const todos = gente.flatMap((q) => vaos(d.horarios, q.id).map(([de, ate]) => ({ q, de: Math.max(de, 0), ate, foi: ate <= d.minuto }))).sort((a, b) => a.de - b.de);
    const prox = todos.find((x) => !x.foi && x.ate - Math.max(x.de, d.minuto) >= 30);
    const [antes, agora] = [HORARIOS.find((x) => x.id === 'nair')!, d.horarios.find((x) => x.id === 'nair')!];
    const mudou = antes.de !== agora.de || antes.prof !== agora.prof;
    return {
      frase: prox ? `${hora(Math.max(prox.de, Math.ceil(d.minuto / 15) * 15))}, com ${curto(prox.q)}.` : 'Hoje não sobrou horário.',
      sub: mudou && gente.some((q) => q.id === antes.prof || q.id === agora.prof) ? `Já contando que Nair foi das ${hora(antes.de)} para as ${hora(agora.de)}${antes.prof === agora.prof ? '' : `, com ${nome(agora.prof)}`}.` : 'Meia hora ou mais, entre um paciente e outro.',
      linhas: todos.filter((x) => quem || !x.foi).slice(0, 6).map((x) => ({ id: x.q.id + x.de, nome: `${hora(x.de)} às ${hora(x.ate)}`, sub: quem ? '' : curto(x.q), valor: x.foi ? 'Passou vago' : 'Livre' })),
    };
  }
  if (p.tema === 'atendidos' || p.tema === 'quem_vem') {
    if (p.quando.diz !== 'hoje') return null;
    const vem = p.tema === 'quem_vem';
    const v = d.horarios.filter((x) => (!quem || x.prof === quem.id) && (vem ? x.de > d.minuto : x.de + x.dura <= d.minuto)).sort((a, b) => a.de - b.de);
    return {
      frase: `${v.length === 1 ? '1 pessoa' : `${v.length} pessoas`}${quem ? ` com ${curto(quem)}` : ''} ${vem ? 'ainda hoje' : 'até agora'}.`,
      sub: '',
      linhas: v.slice(0, 5).map((x) => ({ id: x.id, nome: x.nome, sub: `${hora(x.de)}, ${x.tipo.toLowerCase()}${quem ? '' : `, ${nome(x.prof)}`}` })),
    };
  }
  return null;
}
