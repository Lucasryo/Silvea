import { semAcento } from '../../nucleo/texto';
import type { Dia } from '../../nucleo/tipos';
import type { Dose, Prevencao, PrevencaoVencendo, TipoPrevencao, TutorCurto, Vencendo } from '../tipos';

export interface Vacina { nome: string; doses: Dose[]; proxima: string | null }
/** Junta as doses da mesma vacina. O que vale para a próxima é a dose mais nova: a data que a antiga pedia já foi atendida. */
export function porVacina(l: Dose[]): Vacina[] {
  const m = new Map<string, Dose[]>();
  for (const d of [...l].sort((a, b) => b.aplicada_em.localeCompare(a.aplicada_em))) {
    const k = semAcento(d.vacina.trim());
    m.set(k, [...(m.get(k) ?? []), d]);
  }
  return [...m.values()].map((doses) => ({ nome: doses[0]!.vacina, doses, proxima: doses[0]!.proxima_em })).sort((a, b) => (a.proxima ?? '9').localeCompare(b.proxima ?? '9') || a.nome.localeCompare(b.nome));
}
export const proximaDose = (l: Dose[]): Vacina | undefined => porVacina(l).find((v) => v.proxima);

/** Vermífugo, pulga, carrapato e o que mais protege o animal entre uma vacina e outra. */
export const PREVENCOES: { v: TipoPrevencao; t: string }[] = [
  { v: 'vermifugo', t: 'Vermífugo' }, { v: 'pulgas', t: 'Pulgas' }, { v: 'carrapato', t: 'Carrapato' }, { v: 'outro', t: 'Outro' },
];
/** "Vermífugo, Drontal". Em "outro", ou quando o produto já diz o que é, só o produto. */
export function dizPrevencao(p: { tipo: TipoPrevencao; produto: string }): string {
  const t = PREVENCOES.find((x) => x.v === p.tipo)!.t;
  return p.tipo === 'outro' || semAcento(p.produto).includes(semAcento(t).slice(0, 5)) ? p.produto : `${t}, ${p.produto}`;
}

export type Dado = { q: 'vacina'; id: string; em: Dia; nome: string; proxima: Dia | null; d: Dose } | { q: 'prevencao'; id: string; em: Dia; nome: string; proxima: Dia | null; d: Prevencao };
/** O que vence, do mais perto ao mais longe, e o que já foi dado, do mais novo ao mais antigo. Só a última de cada uma ainda pede outra. */
export function carteira(doses: Dose[], prevencoes: Prevencao[]): { vence: Dado[]; dados: Dado[] } {
  const dados: Dado[] = [
    ...doses.map((d) => ({ q: 'vacina' as const, id: d.id, em: d.aplicada_em, nome: d.vacina, proxima: d.proxima_em, d })),
    ...prevencoes.map((d) => ({ q: 'prevencao' as const, id: d.id, em: d.dado_em, nome: dizPrevencao(d), proxima: d.proxima_em, d })),
  ].sort((a, b) => b.em.localeCompare(a.em) || b.id.localeCompare(a.id));
  const vistas = new Set<string>();
  const vence = dados.filter((x) => {
    const k = x.q === 'vacina' ? `v ${semAcento(x.nome.trim())}` : x.d.tipo === 'outro' ? `o ${semAcento(x.d.produto.trim())}` : x.d.tipo;
    if (vistas.has(k)) return false;
    vistas.add(k);
    return x.proxima !== null;
  });
  return { vence: vence.sort((a, b) => a.proxima!.localeCompare(b.proxima!)), dados };
}

/** Uma linha da lista de quem chamar, venha de vacina ou de prevenção. */
export interface AChamar { id: string; q: 'vacina' | 'prevencao'; paciente: { id: string; nome: string }; tutor?: TutorCurto | null; telefone: string | null; /** Vazio para quem não lê prontuário. */ o_que: string | null; proxima_em: Dia; mensagem: string }
export const daVacina = (v: Vencendo): AChamar => ({ id: v.id, q: 'vacina', paciente: v.paciente, tutor: v.tutor ?? null, telefone: v.telefone, o_que: v.vacina && v.vacina + (v.dose ? `, ${v.dose.toLowerCase()}` : ''), proxima_em: v.proxima_em, mensagem: v.mensagem });
export const daPrevencao = (v: PrevencaoVencendo): AChamar => ({ id: v.id, q: 'prevencao', paciente: v.paciente, tutor: v.tutor ?? null, telefone: v.telefone, o_que: dizPrevencao(v), proxima_em: v.proxima_em, mensagem: v.mensagem });
export interface Fio { itens: AChamar[]; cursor: string | null }
/**
 * Duas listas por página viram uma, por data. Enquanto uma delas tem mais páginas, só aparece o que já se sabe que
 * vem antes: mostrar adiante deixaria um buraco no meio. `falta` diz qual buscar para seguir.
 */
export function junta(...fios: Fio[]): { itens: AChamar[]; falta: number | null } {
  const presos = fios.map((f, i) => ({ i, ate: f.cursor ? (f.itens.at(-1)?.proxima_em ?? '') : null })).filter((x): x is { i: number; ate: string } => x.ate !== null).sort((a, b) => a.ate.localeCompare(b.ate));
  const ate = presos[0]?.ate;
  return { itens: fios.flatMap((f) => f.itens).filter((x) => ate === undefined || x.proxima_em <= ate).sort((a, b) => a.proxima_em.localeCompare(b.proxima_em) || a.paciente.nome.localeCompare(b.paciente.nome)), falta: presos[0]?.i ?? null };
}
