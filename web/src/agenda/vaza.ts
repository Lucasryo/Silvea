import { diaDaSemana, instante, partes, somaDias } from '../nucleo/tempo';
import type { AgendaResposta, Compromisso, Dia, Espera, Id, Instante, Profissional } from '../nucleo/tipos';
import type { Centavos } from '../nucleo/tipos';
import { periodoDe } from './vaga';

export interface Conta { aberto_min: number; usado_min: number; vazio_min: number; falta_min: number; desmarcou_min: number; faltas: number; desmarcados: number; vieram: number; atrasados: number; atraso_min: number }
export interface Celula { dia: number; hora: number; conta: Conta; valor?: { falta: Centavos; desmarcou: Centavos; vazio: Centavos } }
export interface Mapa { de: Dia; ate: Dia; dias: number; hora_vale: Centavos | null; celulas: Celula[] }
export type Olha = 'tudo' | 'vazio' | 'falta' | 'desmarcou' | 'atraso';

export const parado = (c: Conta): number => c.vazio_min + c.falta_min + c.desmarcou_min;
/** A fala do alto. Arredondar nunca diz que tudo parou quando houve gente, nem que nada parou quando parou. */
export function deCadaDez(parou: number, aberto: number): string {
  if (aberto <= 0 || parou <= 0) return 'Toda hora aberta teve gente.';
  if (parou >= aberto) return 'Nenhuma hora aberta teve gente.';
  const [dez, cem] = [Math.round((10 * parou) / aberto), Math.round((100 * parou) / aberto)];
  if (dez > 0 && dez < 10) return `De cada 10 horas abertas, ${dez === 1 ? '1 ficou parada' : `${dez} ficaram paradas`}.`;
  if (cem < 1) return 'De cada 100 horas abertas, menos de uma ficou parada.';
  return cem > 99 ? 'De cada 100 horas abertas, nem uma inteira teve gente.' : `De cada 100 horas abertas, ${cem === 1 ? '1 ficou parada' : `${cem} ficaram paradas`}.`;
}
/** O que estava marcado e não veio, pelo preço de cada um. Hora que nunca teve ninguém não é dinheiro perdido. */
export const perdidoMarcado = (v: Celula[]): Centavos => v.reduce((s, x) => s + (x.valor ? x.valor.falta + x.valor.desmarcou : 0), 0);
/** Quanto da hora se perdeu, de 0 a 1, pelo que se está olhando. */
export function parte(x: Celula, o: Olha): number {
  const c = x.conta;
  if (o === 'atraso') return c.vieram ? c.atrasados / c.vieram : 0;
  const min = { tudo: parado(c), vazio: c.vazio_min, falta: c.falta_min, desmarcou: c.desmarcou_min }[o];
  return c.aberto_min ? min / c.aberto_min : 0;
}
/** Quanto pesa: em minutos, para dizer onde mais vaza. Uma hora quase sempre fechada não ganha de uma aberta toda semana. */
export function peso(x: Celula, o: Olha): number {
  const c = x.conta;
  return o === 'atraso' ? c.atraso_min : { tudo: parado(c), vazio: c.vazio_min, falta: c.falta_min, desmarcou: c.desmarcou_min }[o];
}
/** Cinco passos: o olho separa cinco tons, não cem. */
export const passo = (p: number, maior: number): number => (p <= 0 || maior <= 0 ? 0 : Math.max(1, Math.min(5, Math.ceil((p / maior) * 5))));
export const pior = (v: Celula[], o: Olha, n = 3): Celula[] => [...v].filter((x) => peso(x, o) > 0).sort((a, b) => peso(b, o) - peso(a, o) || a.dia - b.dia || a.hora - b.hora).slice(0, n);

export function soma(v: Celula[]): Conta {
  const z = { aberto_min: 0, usado_min: 0, vazio_min: 0, falta_min: 0, desmarcou_min: 0, faltas: 0, desmarcados: 0, vieram: 0, atrasados: 0, atraso_min: 0 };
  for (const x of v) for (const k of Object.keys(x.conta) as (keyof Conta)[]) z[k] += x.conta[k];
  return z;
}

/** A próxima vez em que este dia e esta hora estão livres, com quem atende nela. Olha as semanas que vierem lidas. */
export function proximo(dia: number, hora: number, profs: Profissional[], lido: Pick<AgendaResposta, 'compromissos' | 'bloqueios'>, desde: Dia, semanas: number, fuso: string, agora: number): { inicio: Instante; profissional_id: Id; cabe_min: number } | null {
  for (let i = 0; i < semanas * 7; i++) {
    const d = somaDias(desde, i);
    if (diaDaSemana(d) !== dia) continue;
    for (const p of profs) {
      const turno = p.expediente?.find((e) => e.dia === dia && e.de_min < hora * 60 + 60 && e.ate_min > hora * 60);
      if (!turno) continue;
      for (let min = Math.max(hora * 60, turno.de_min); min < hora * 60 + 60; min += 15) {
        const inicio = instante(d, min, fuso);
        const de = Date.parse(inicio);
        if (de <= agora) continue;
        // Até onde vai o tempo livre: o fim do turno ou o próximo horário tomado. Tomado agora dá zero.
        const tomados = [...lido.compromissos.filter((c: Compromisso) => c.profissional_id === p.id && c.situacao !== 'cancelado' && c.situacao !== 'faltou'), ...lido.bloqueios.filter((b) => (!b.profissional_id || b.profissional_id === p.id) && (!b.sala_id || b.sala_id === p.sala_id))];
        const fim = tomados.filter((x) => Date.parse(x.fim) > de).reduce((m, x) => Math.min(m, Math.max(de, Date.parse(x.inicio))), de + (turno.ate_min - min) * 60_000);
        const cabe_min = (fim - de) / 60_000;
        if (cabe_min >= 30) return { inicio, profissional_id: p.id, cabe_min };
      }
    }
  }
  return null;
}
/** Da lista de espera, quem serve para aquele horário: com quem quer, o que faz e quando pode. */
export function serve(v: Espera[], inicio: Instante, p: Profissional | undefined, fuso: string, cabe = Infinity): Espera[] {
  const { dia, min } = partes(inicio, fuso);
  return v.filter((e) => (!e.profissional_id || e.profissional_id === p?.id) && Boolean(p?.tipos.some((t) => t.id === e.tipo_id && t.duracao_min <= cabe)) && (!e.dias?.length || e.dias.includes(diaDaSemana(dia))) && (!e.periodos?.length || e.periodos.includes(periodoDe(min))));
}
