/** Das medidas ao corpo: acha a forma que tem o peso, a altura e as voltas de fita que a pessoa tem. */
import { Corpo, type Estado, type Fitas } from './forma';
import { MEDIDAS, type Medida } from './malha';

export type Medidas = Partial<Record<Medida | 'peso' | 'altura', number | null>>;
export interface Pessoa { sexo: number; idade: number }
/** `limite`: a medida passou do que o desenho alcança. O número digitado continua valendo. */
export interface Achado { estado: Estado; limite: Medida[]; kg: number; /** quanto os braços podem descer */ bracos: number }

/** Quilos por litro do corpo com ar no pulmão, perto de 1. */
const DENSO = 1;
/** Altura média do adulto brasileiro, em cm (IBGE, POF 2008-2009): só para o desenho de quem ainda não foi medido. */
const ALTURA = [161, 173];
const CORPO = [-0.9, 2.2] as const;
const APERTA = [-0.32, 0.6] as const;
const entre = (v: number, [a, b]: readonly [number, number]): number => Math.max(a, Math.min(b, v));
const vale = (v: number | null | undefined, a: number, b: number): number | null => (typeof v === 'number' && v >= a && v <= b ? v : null);
/** Número pela metade ("7" a caminho de 72) não mexe no corpo. */
const FAIXA: Record<Medida, [number, number]> = { cintura: [40, 220], quadril: [50, 240], braco: [12, 80], panturrilha: [16, 80] };
export const doDesenho = (m: Medidas): Medidas => ({
  peso: vale(m.peso, 25, 350),
  altura: vale(m.altura, 120, 230),
  ...Object.fromEntries(MEDIDAS.map((k) => [k, vale(m[k], ...FAIXA[k])])),
});

/** Zero de uma conta que só sobe, por falsa posição (Illinois). */
function zero(f: (x: number) => number, a: number, b: number, folga: number): number {
  let fa = f(a);
  let fb = f(b);
  if (fa >= 0) return a;
  if (fb <= 0) return b;
  let x = a;
  let lado = 0;
  for (let i = 0; i < 24; i++) {
    x = (a * fb - b * fa) / (fb - fa);
    const y = f(x);
    if (Math.abs(y) < folga) break;
    if (y < 0) {
      a = x;
      fa = y;
      if (lado < 0) fb /= 2;
      lado = -1;
    } else {
      b = x;
      fb = y;
      if (lado > 0) fa /= 2;
      lado = 1;
    }
  }
  return x;
}

/**
 * O que foi medido manda. O resto sai do peso: a forma que tem aquele volume.
 * `herda` é quanto cada parte fugia da proporção na consulta vizinha, para a parte que hoje ninguém mediu.
 */
export function acha(c: Corpo, medidas: Medidas, quem: Pessoa, herda?: Estado): Achado {
  const m = doDesenho(medidas);
  const altura = (m.altura ?? (herda ? herda.altura * 100 : ALTURA[0]! + (ALTURA[1]! - ALTURA[0]!) * quem.sexo)) / 100;
  const solto = (): Fitas => Object.fromEntries(MEDIDAS.map((k) => [k, m[k] ? 0 : (herda?.aperta[k] ?? 0)])) as Fitas;
  const e: Estado = { sexo: quem.sexo, corpo: herda?.corpo ?? 0, forte: herda?.forte ?? 0, velho: Math.max(0, Math.min(0.8, (quem.idade - 45) / 40)), altura, aperta: solto() };
  const medidos = MEDIDAS.filter((k) => m[k]);
  /** Ajusta as partes medidas deste corpo. O fator é direto; a segunda volta tira o que uma parte puxou da outra. */
  const ajusta = (voltas: number): void => {
    e.aperta = solto();
    c.molda(e);
    for (let i = 0; i < voltas && medidos.length; i++) {
      for (const k of medidos) e.aperta[k] = entre(((1 + e.aperta[k]) * m[k]!) / c.mede(k) - 1, APERTA);
      c.molda(e);
    }
  };
  const pesa = (v: number) => (corpo: number): number => {
    e.corpo = corpo;
    ajusta(1);
    return c.volume() * DENSO - v;
  };
  if (m.peso) {
    if (m.cintura) {
      // Pesa muito e tem a cintura fina: o que há a mais é músculo.
      const dela = m.cintura;
      e.forte = 0;
      medidos.length = 0;
      e.corpo = zero(pesa(m.peso), ...CORPO, 0.3);
      ajusta(0);
      e.forte = Math.max(0, Math.min(1, (0.95 - dela / c.mede('cintura')) / 0.15)) * Math.max(0, Math.min(1, 1.2 - e.corpo));
      medidos.push(...MEDIDAS.filter((k) => m[k]));
    }
    e.corpo = zero(pesa(m.peso), ...CORPO, 0.05);
  } else if (medidos.length && !herda) {
    // Sem o peso, vale o corpo que menos precisa ser puxado para bater com a fita.
    const foge = (corpo: number): number => {
      e.corpo = corpo;
      e.aperta = solto();
      c.molda(e);
      return medidos.reduce((s, k) => s + Math.log(c.mede(k) / m[k]!), 0);
    };
    e.corpo = zero(foge, CORPO[0], CORPO[1], 0.002);
  } else if (!herda) e.corpo = zero(pesa(22.5 * altura * altura), ...CORPO, 0.1);
  ajusta(4);
  const limite = medidos.filter((k) => Math.abs(c.mede(k) - m[k]!) > 1);
  return { estado: { ...e, aperta: { ...e.aperta } }, limite, kg: c.volume() * DENSO, bracos: c.descem(altura) };
}

export function idade(nasceu: string | null | undefined, em: string): number | null {
  if (!nasceu) return null;
  const [a, b] = [nasceu.slice(0, 10), em.slice(0, 10)];
  return Number(b.slice(0, 4)) - Number(a.slice(0, 4)) - (b.slice(5) < a.slice(5) ? 1 : 0);
}
/** Só com os dois da mesma vez: é a conta que o servidor grava. */
export const imc = (m: Medidas): number | null => (m.peso && m.altura && m.altura >= 30 ? Math.round((m.peso / (m.altura / 100) ** 2) * 10) / 10 : null);
/** Cortes de adulto da OMS, a partir dos 20 anos. */
export const CORTES = [18.5, 25, 30, 35, 40] as const;
export function faixa(v: number): string {
  const i = CORTES.findIndex((c) => v < c);
  const n = (x: number): string => x.toLocaleString('pt-BR', { minimumFractionDigits: 1 });
  if (i === 0) return `abaixo de ${n(CORTES[0])}`;
  if (i < 0) return `${n(CORTES[4])} ou mais`;
  return `de ${n(CORTES[i - 1]!)} a ${n(Math.round((CORTES[i]! - 0.1) * 10) / 10)}`;
}
