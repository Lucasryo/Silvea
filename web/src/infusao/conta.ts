/** As contas da folha de infusão. São do que a pessoa escreveu: nada aqui escolhe dose nem tempo. */
import type { Checagem, Instante, ItemInfusao, Via } from '../nucleo/tipos';
import { semAcento } from '../nucleo/texto';

const MIN = 60_000;
export const TROCA = 5;
export const VIAS: Record<Via, string> = { ev: 'Na veia', im: 'No músculo', sc: 'Sob a pele', vo: 'Pela boca', outra: 'Outra via' };
/** As que a folha oferece. `outra` ainda não se escolhe: só aparece no item que já veio com ela. */
export const viasDe = (v: Via): Via[] => (Object.keys(VIAS) as Via[]).filter((x) => x !== 'outra' || v === 'outra');
const porMinuto = (i: ItemInfusao): number | null => (i.via === 'ev' && i.volume_ml && i.minutos ? i.volume_ml / i.minutos : null);
/** Vinte gotas por mL, o equipo comum. */
export const gotas = (i: ItemInfusao): number | null => ((v) => (v === null ? null : Math.round(v * 20)))(porMinuto(i));
export const mlh = (i: ItemInfusao): number | null => ((v) => (v === null ? null : Math.round(v * 600) / 10))(porMinuto(i));
export function faltaNoItem(i: ItemInfusao): string {
  if (!i.dose.trim()) return 'a dose';
  if (i.via === 'outra') return i.observacao.trim() ? '' : 'dizer por onde';
  if (i.via !== 'ev') return '';
  return !i.volume_ml ? 'o volume' : !i.minutos ? 'o tempo' : '';
}
/** Uma bolsa depois da outra. O que é só se precisar fica sem hora. */
export function horarios(inicio: Instante | null, itens: ItemInfusao[]): ({ de: number; ate: number } | null)[] {
  let fim: number | null = null;
  return itens.map((i) => {
    if (!inicio || i.se_necessario) return null;
    const de: number = fim === null ? Date.parse(inicio) : fim + (i.espera_min ?? TROCA) * MIN;
    fim = de + (i.minutos ?? 0) * MIN;
    return { de, ate: fim };
  });
}
/** O tempo de poltrona, do começo da primeira ao fim da última. */
export function poltrona(itens: ItemInfusao[]): number {
  const h = horarios('2026-01-01T00:00:00Z', itens).filter((x) => x !== null);
  return h.length ? (h[h.length - 1]!.ate - h[0]!.de) / MIN : 0;
}
/** Quanto da bolsa o volume ocupa: a bolsa certa é a menor em que ele cabe. */
export function cheia(v: number | null): number {
  if (!v) return 0;
  return Math.min(100, (v / ([50, 100, 250, 500, 1000].find((b) => b >= v) ?? v)) * 88);
}
/** Cor do líquido, para reconhecer de longe. É só desenho: quem confere lê o rótulo. */
export function corDa(nome: string): string {
  const t = semAcento(nome);
  return /complexo b|vitamina b/.test(t) ? '#F2A20C' : /ferro|ferrico/.test(t) ? '#8A3B1E' : /vitamina c|ascorbic/.test(t) ? '#EFC93D' : '#8FBFCB';
}
/** O registro que vale: o último que ninguém corrigiu. */
export const valeDe = (item: string, c: Checagem[]): Checagem | undefined => c.findLast((x) => x.item_id === item && !x.corrigida);

export interface Agora {
  /** A bolsa que corre, com o quanto ainda tem. */
  corre: { item: ItemInfusao; desde: number; ate: number; resta: number; nivel: number } | null;
  /** A próxima que espera registro. */
  proxima: { item: ItemInfusao; as: number | null; atraso: number } | null;
}
/** Lido só do que a enfermagem registrou: a bolsa corre desde a hora do registro, pelo tempo prescrito. */
export function agoraNa(f: { inicio: Instante | null; itens: ItemInfusao[]; checagens: Checagem[] }, agora: number): Agora {
  let corre: Agora['corre'] = null;
  let proxima: Agora['proxima'] = null;
  const h = horarios(f.inicio, f.itens);
  f.itens.forEach((i, k) => {
    const c = valeDe(i.id, f.checagens);
    if (c?.tipo === 'feito' && i.via === 'ev' && i.minutos) {
      const desde = Date.parse(c.hora);
      const ate = desde + i.minutos * MIN;
      if (ate > agora && (!corre || desde > corre.desde)) {
        const parte = Math.min(1, (ate - agora) / (ate - desde));
        corre = { item: i, desde, ate, resta: Math.ceil((ate - agora) / MIN), nivel: cheia(i.volume_ml) * parte };
      }
    }
    if (!c && !i.se_necessario && !proxima) proxima = { item: i, as: h[k]?.de ?? null, atraso: h[k] ? Math.max(0, Math.floor((agora - h[k].de) / MIN)) : 0 };
  });
  return { corre, proxima };
}
/** `9:5` não é hora. `0956` é 09:56. */
export function leHora(t: string): number | null {
  const m = /^(\d{1,2}):?(\d{2})$/.exec(t.trim());
  return m && Number(m[1]) < 24 && Number(m[2]) < 60 ? Number(m[1]) * 60 + Number(m[2]) : null;
}
/** Passa da meia-noite: 23:50 dito às 00:10 é de ontem. Qualquer outra hora à frente ainda não chegou. */
export function quandoFoi(min: number, agora: number): 'hoje' | 'ontem' | 'futuro' {
  return min <= agora ? 'hoje' : min - agora > 720 ? 'ontem' : 'futuro';
}
export const novoItem = (id: string, m: { id: string | null; nome: string }): ItemInfusao => ({ id, medicamento_id: m.id, medicamento: m.nome, dose: '', diluente: '', volume_ml: null, minutos: null, via: 'ev', se_necessario: false, espera_min: null, observacao: '' });
/** Só o que a pessoa escreveu. A conta quem faz de novo é o servidor. */
export const limpo = (i: ItemInfusao): ItemInfusao => ({ id: i.id, medicamento_id: i.medicamento_id, medicamento: i.medicamento, dose: i.dose, diluente: i.diluente, volume_ml: i.volume_ml, minutos: i.minutos, via: i.via, se_necessario: i.se_necessario, espera_min: i.espera_min, observacao: i.observacao });
export const preparo = (i: ItemInfusao): string => [i.diluente, i.volume_ml ? `${i.volume_ml} mL` : '', VIAS[i.via].toLowerCase()].filter(Boolean).join(', ');
