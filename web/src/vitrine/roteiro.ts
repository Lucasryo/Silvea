/** O que cada capítulo faz enquanto a página rola. Só conta: `u` vai de 0 a 1 dentro da cena, `f` é quanto a gota já virou peça. */
import type { Ponto } from '../corpo/dados';
import { escala, giraX, giraY, move, mul, type M4 } from '../corpo/matriz';

export const CLINICAS = ['medica', 'odontologia', 'veterinaria', 'nutricao', 'psicologia', 'fisioterapia', 'fonoaudiologia', 'terapia-ocupacional', 'estetica', 'podologia'] as const;
export type Clinica = (typeof CLINICAS)[number];
/** O arquivo de cada uma. As que não estão aqui nascem de conta, sem baixar nada. */
export const ARQUIVO: Partial<Record<Clinica, string>> = { medica: 'coracao', odontologia: 'boca', veterinaria: 'cao', fisioterapia: 'perna', 'terapia-ocupacional': 'mao', estetica: 'busto', podologia: 'pe' };

/** 0 louça e osso, 1 âmbar, 2 raio X, 3 fruta, 4 água, 5 carne, 6 pele, 7 pelo. O âmbar é só da gota: nenhuma peça usa. */
export type Material = 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7;
export interface Desenho {
  q: string;
  m: M4;
  mat: Material;
  f: number;
  /** De onde a peça se dobra para caber na gota, no espaço dela. */
  c?: Ponto;
  cor?: Ponto;
  ve?: number;
  pulso?: number;
  /** Só aparece deste lado do plano: normal e distância, no mundo. */
  corte?: [number, number, number, number];
  cresce?: number;
  /** Some no escuro entre as duas alturas; o terceiro diz para que lado. */
  faixa?: [number, number, 1 | -1];
  voz?: number;
}
export interface Risco { a: Ponto; b: Ponto; largo: Ponto; tom: [number, number, number, number]; fino: number }
export interface Cena { desenhos: Desenho[]; riscos: Risco[]; luz: number; fio?: number }
export interface Lugar {
  /** Meio da peça no mundo. */
  p: Ponto;
  e: number;
  /** De que lado a peça fica: 1 à direita do texto, -1 à esquerda. */
  lado: 1 | -1;
  T: number;
  /** O mouse, ou o dedo: quanto a peça se vira para ele. */
  mx: number;
  my: number;
  /** Quanto cabe para cada lado do meio. */
  vao: number;
}

export const prende = (x: number, a = 0, b = 1): number => Math.min(b, Math.max(a, x));
export const suave = (x: number, a = 0, b = 1): number => {
  const t = prende((x - a) / (b - a || 1));
  return t * t * (3 - 2 * t);
};
const vai = (a: number, b: number, t: number): number => a + (b - a) * t;
export function giraZ(a: number): M4 {
  const [c, s] = [Math.cos(a), Math.sin(a)];
  return new Float32Array([c, s, 0, 0, -s, c, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
}
const cadeia = (...m: M4[]): M4 => m.reduce(mul);

/** Entra da gota, vive e volta para a gota. Nas duas pontas é sempre a mesma gota no mesmo lugar: por isso nada corta. */
export function tempo(t: number): { f: number; u: number; fora: number } {
  const entra = suave(t, 0.02, 0.24);
  const sai = suave(t, 0.84, 0.985);
  return { f: entra * (1 - sai), u: prende((t - 0.12) / 0.74), fora: suave(t, 0, 0.2) * (1 - suave(t, 0.84, 1)) };
}
/** O texto fica enquanto a peça está inteira. */
export const falando = (t: number): boolean => t > 0.13 && t < 0.83;

/** Duas batidas e um descanso, como o de verdade. */
export function batida(T: number): number {
  const x = (T * 1.05) % 1;
  return Math.exp(-(((x - 0.12) / 0.055) ** 2)) + 0.55 * Math.exp(-(((x - 0.33) / 0.07) ** 2));
}

const DENTE: Ponto = [1.12, 1.085, 1.02];
const OSSO: Ponto = [1.02, 0.97, 0.88];
const MUSCULO: Ponto = [0.60, 0.075, 0.070];
const ARTERIA: Ponto = [0.74, 0.085, 0.075];
const VEIA: Ponto = [0.13, 0.22, 0.46];
const LA: Ponto = [0.16, 0.27, 0.66];
const NACAR: Ponto = [1.16, 1.17, 1.19];
const PELO: Ponto = [0.96, 0.95, 0.93];
/** Três peles, porque o Brasil é assim. */
const PELE = { mao: [0.46, 0.315, 0.245], busto: [0.86, 0.675, 0.59], pe: [0.70, 0.51, 0.42] } satisfies Record<string, Ponto>;
export const DENTES = ['46', '16', '17', '15', '14', '13', '12', '11', '47', '45', '44', '43', '42', '41'];
/** Onde fica o meio do molar que abre o capítulo. */
const MOLAR: Ponto = [-0.71, -0.21, -0.25];
const JOELHO: Ponto = [0, -0.02, -0.1];

type Faz = (l: Lugar, u: number, f: number) => Cena;
const base = (l: Lugar, e: number, ry: number, rx: number): M4 => cadeia(move(...l.p), giraX(rx + l.my * 0.10), giraY(ry + l.mx * 0.22), escala(l.e * e));

const FAZ: Record<Clinica, Faz> = {
  medica(l, u, f) {
    // De dentro do peito para fora: primeiro o coração, depois o rio inteiro que sai dele.
    const longe = suave(u, 0.30, 0.86);
    const e = vai(0.98, 0.20, longe) * (1 + batida(l.T) * vai(0.035, 0.10, longe));
    const m = base({ ...l, p: [l.p[0], l.p[1] + 0.32 * longe * l.e, l.p[2]] }, e, -0.35 + u * 1.5, 0.08);
    const cresce = suave(u, 0.22, 0.80) * 24;
    return { luz: 0, riscos: [], desenhos: [{ q: 'coracao', m, mat: 5, f, cor: MUSCULO, pulso: batida(l.T) * 0.16 }, ...(cresce > 0.8 && f > 0.6 ? (['arterias', 'veias'] as const).map((q): Desenho => ({ q, m, mat: 5, f: 1, cor: q === 'veias' ? VEIA : ARTERIA, cresce: cresce > 23.6 ? 99 : cresce, ve: suave(f, 0.6, 1), pulso: q === 'veias' ? 0.12 : 0.08 + batida(l.T - 0.12) * 0.30 })) : [])] };
  },
  odontologia(l, u, f) {
    // Um dente sozinho, do tamanho de uma escultura. Os outros chegam de longe e a boca se monta em volta dele.
    const k = suave(u, 0.24, 0.56);
    const abre = suave(u, 0.60, 0.92);
    const e = vai(3.1, 1.06, k);
    const g = base(l, e, vai(0.9, -0.45, u) + (1 - k) * 0.5, vai(0.12, 0.20, u));
    const d: Desenho[] = [];
    DENTES.forEach((n, i) => {
      for (const esq of [false, true]) {
        const um = n === '46' && !esq;
        const cima = n < '30';
        const chega = um ? 1 : suave(u, 0.25 + (i / DENTES.length) * 0.14, 0.46 + (i / DENTES.length) * 0.18);
        if (chega <= 0.001) continue;
        const s = esq ? -1 : 1;
        const vem: Ponto = um ? [-MOLAR[0] * (1 - k), -MOLAR[1] * (1 - k), -MOLAR[2] * (1 - k)] : [-s * (1 - chega) * 2.4, (cima ? 1 : -1) * (1 - chega) * 1.5, (1 - chega) * 1.8];
        const y = (cima ? 1 : -1) * (0.05 + abre * 0.20);
        const m = cadeia(g, move(vem[0], vem[1] + y * k, vem[2]), um ? escala(1) : giraZ((1 - chega) * s * 2));
        d.push({ q: `d${n}${esq ? 'e' : ''}`, m, mat: 0, f: um ? f : Math.min(f, chega > 0.02 ? 1 : 0), c: um ? MOLAR : [0, 0, 0], cor: DENTE, ve: um ? 1 : suave(chega, 0, 0.3), pulso: um ? suave(u, 0.6, 0.85) * (0.10 + 0.04 * Math.sin(l.T * 2)) : 0 });
      }
    });
    return { luz: 0.15 + u * 0.5, riscos: [], desenhos: d };
  },
  veterinaria(l, u, f) {
    // A luz passa e o que está por dentro aparece. O coração já estava batendo.
    const m = base(l, 1.16, -l.lado * (Math.PI / 2 - 0.35 + u * 0.55), 0.10);
    const passa = suave(u, 0.24, 0.72);
    const x = l.p[0] + vai(1.45, -1.45, passa) * l.e;
    const corre = passa > 0 && passa < 1;
    const pele = passa >= 1 ? undefined : ([1, 0, 0, corre ? x : 90] as [number, number, number, number]);
    const osso = passa <= 0 ? undefined : ([-1, 0, 0, corre ? -x : 90] as [number, number, number, number]);
    const d: Desenho[] = [];
    if (osso) d.push({ q: 'cao-ossos', m, mat: 0, f, cor: OSSO, corte: osso, c: [0, 0.1, 0] }, { q: 'cao-coracao', m, mat: 5, f, cor: ARTERIA, corte: osso, pulso: 0.25 + batida(l.T * 1.25) * 0.5, c: [0, 0.1, 0] });
    if (pele) for (const q of ['cao-pele', 'cao-nariz', 'cao-olhos']) d.push({ q, m, mat: q === 'cao-pele' ? 7 : 0, f, cor: q === 'cao-pele' ? PELO : [0.045, 0.04, 0.04], corte: pele, c: [0, 0.1, 0] });
    if (osso) d.push({ q: 'cao-pele', m, mat: 2, f, corte: osso, c: [0, 0.1, 0], ve: 0.62 });
    return { luz: -0.2, desenhos: d, riscos: corre ? [linha([x, -3, 0.4], [x, 3, 0.4], [0.32, 0, 0], Math.sin(passa * Math.PI))] : [] };
  },
  nutricao(l, u, f) {
    // Inteira, de perto; depois se abre no ar em rodelas e torna a fechar.
    const abre = suave(u, 0.24, 0.55) * (1 - suave(u, 0.90, 1));
    const g = cadeia(base(l, vai(1.02, 0.80, abre), vai(0.4, -0.95, suave(u, 0.1, 0.6)) * l.lado, 0.18), giraZ(-0.35 * l.lado));
    const n = 7;
    return { luz: u * 0.9 - 0.3, riscos: [], desenhos: Array.from({ length: n }, (_, i): Desenho => {
      const x = (i - (n - 1) / 2) * abre * 0.30;
      return { q: `laranja${i}`, m: cadeia(g, move(x, Math.sin(i * 1.3 + l.T * 0.8) * 0.03 * abre, 0), giraX(u * 2.2 + (i - 3) * 0.12 * abre + l.T * 0.05)), mat: 3, f, c: [-x * 0.2, 0, 0] };
    }) };
  },
  psicologia(l, u, f) {
    // Um nó que ninguém puxa: ele se solta no tempo dele e vira uma linha.
    const k = suave(u, 0.16, 0.86);
    const p: Ponto = [vai(l.p[0], 0, k), vai(l.p[1], l.p[1] > 0.1 ? l.p[1] : -0.98, k), 0];
    return { luz: u * 0.6, riscos: [], fio: k, desenhos: [{ q: 'fio', m: base({ ...l, p }, vai(1.0, 1.0 / l.e, k), (1 - k) * (0.6 + l.T * 0.12 + u * 2), 0.1 * (1 - k)), mat: 0, f, cor: LA, pulso: 0.10 }] };
  },
  fisioterapia(l, u, f) {
    // O joelho dobra e estica; cada volta vai um pouco mais longe, e a luz guarda o arco.
    const a = u < 0.45 ? vai(1.75, 0.95, suave(u, 0.08, 0.24)) + suave(u, 0.26, 0.44) * 0.55 : vai(1.5, 0.05, suave(u, 0.46, 0.84));
    const g = cadeia(base(l, 1.16, -l.lado * 1.25, 0.04), move(0, 0.05, 0));
    const junta = cadeia(g, move(...JOELHO));
    const r: Risco[] = [];
    const N = 22;
    const forte = suave(u, 0.2, 0.5) * f;
    for (let i = 0; i < N; i++) {
      const [w0, w1] = [a + ((1.75 - a) * i) / N, a + ((1.75 - a) * (i + 1)) / N];
      const em = (w: number, q: number): Ponto => ponto(junta, 0, -Math.cos(w) * q, -Math.sin(w) * q);
      const [p0, p1, d] = [em(w0, 0.80), em(w1, 0.80), em(w0, 0.90)];
      r.push({ a: p0, b: p1, largo: [d[0] - p0[0], d[1] - p0[1], d[2] - p0[2]], tom: [0.62, 0.78, 1, forte * (1 - i / N) ** 1.3 * 0.62], fino: 30 });
    }
    const dobra = (w: number): M4 => cadeia(junta, giraX(w), move(-JOELHO[0], -JOELHO[1], -JOELHO[2]));
    return { luz: -0.35, riscos: r, desenhos: [{ q: 'femur', m: g, mat: 0, f, cor: OSSO }, { q: 'patela', m: cadeia(dobra(a * 0.55), move(0, 0.03 * a, -0.045 * a)), mat: 0, f, cor: OSSO }, { q: 'perna', m: dobra(a), mat: 0, f, cor: OSSO }] };
  },
  fonoaudiologia(l, u, f) {
    // A voz sai do meio em anéis. Começa um fio, falha, e cresce.
    const fala = 0.45 + 0.55 * Math.abs(Math.sin(l.T * 1.7) * Math.sin(l.T * 0.9 + 1));
    return { luz: 0.2, riscos: [], desenhos: [{ q: 'agua', m: base(l, vai(1.0, 1.28, u), 0.3 + u * 0.5, vai(0.72, 0.42, u)), mat: 4, f, voz: vai(0.7, 2.0, suave(u, 0.15, 0.85)) * fala }] };
  },
  'terapia-ocupacional'(l, u, f) {
    // A mão chega no botão. É só um botão, e é o dia inteiro de alguém.
    const perto = suave(u, 0.12, 0.72);
    const g = cadeia(base(l, 1.05, l.lado * vai(-2.3, -1.55, u), 0.12), giraZ(Math.PI + 0.12));
    const mao = cadeia(g, move(0, 0.22, 0));
    // O botão desce até a ponta dos dedos e fica ali, girando de leve.
    const dedo = ponto(mao, 0.16, -1.10, 0.56);
    const b: Ponto = [vai(l.p[0] + 0.75 * l.lado * l.e, dedo[0], perto), vai(l.p[1] + 0.8 * l.e, dedo[1] + Math.sin(l.T * 1.1) * 0.02, perto), vai(1, dedo[2], perto)];
    return { luz: 0.1, riscos: [], desenhos: [{ q: 'mao', m: mao, mat: 6, f, cor: PELE.mao, faixa: [-0.80, -0.30, -1] }, { q: 'botao', m: cadeia(move(...b), giraY(vai(2.4, 0.35, perto) + l.mx * 0.3), giraX(vai(1.6, 0.25, perto)), escala(0.27 * l.e * suave(f, 0.5, 1))), mat: 0, f: 1, cor: NACAR }] };
  },
  estetica(l, u, f) {
    // Quem se move é a luz. O rosto só recebe.
    return { luz: vai(-2.1, 1.0, suave(u, 0.05, 0.95)), riscos: [], desenhos: [{ q: 'busto', m: cadeia(base(l, 1.18, -l.lado * vai(0.95, 0.25, u), 0.02), move(0, -0.06, 0)), mat: 6, f, cor: PELE.busto, faixa: [-0.80, -0.22, 1] }] };
  },
  podologia(l, u, f) {
    // A luz sobe do chão e mostra os vinte e seis ossos que seguram a pessoa em pé.
    const m = cadeia(base(l, 0.98, -l.lado * vai(0.7, 1.9, u), 0.24), move(0, 0.05, 0));
    const passa = suave(u, 0.24, 0.72);
    const y = l.p[1] + vai(-1.25, 1.35, passa) * l.e;
    const corre = passa > 0 && passa < 1;
    const pele = passa >= 1 ? undefined : ([0, -1, 0, corre ? -y : 90] as [number, number, number, number]);
    const osso = passa <= 0 ? undefined : ([0, 1, 0, corre ? y : 90] as [number, number, number, number]);
    const some: [number, number, -1] = [-0.80, -0.30, -1];
    const d: Desenho[] = [];
    if (osso) d.push({ q: 'pe-ossos', m, mat: 0, f, cor: OSSO, corte: osso, faixa: some });
    if (pele) d.push({ q: 'pe', m, mat: 6, f, cor: PELE.pe, corte: pele, faixa: some });
    if (osso) d.push({ q: 'pe', m, mat: 2, f, corte: osso, ve: 0.62, faixa: some });
    return { luz: 0.1, desenhos: d, riscos: corre ? [linha([-6, y, 0.4], [6, y, 0.4], [0, 0.32, 0], Math.sin(passa * Math.PI))] : [] };
  },
};
const linha = (a: Ponto, b: Ponto, largo: Ponto, forca: number): Risco => ({ a, b, largo, tom: [0.72, 0.87, 1, prende(forca * 1.6)], fino: 900 });
const ponto = (m: M4, x: number, y: number, z: number): Ponto => [0, 1, 2].map((r) => m[r]! * x + m[4 + r]! * y + m[8 + r]! * z + m[12 + r]!) as Ponto;

export const capitulo = (c: Clinica, l: Lugar, u: number, f: number): Cena => FAZ[c](l, u, f);

/** No fim, uma lembrança de cada profissão gira em volta da mesma gota. */
const RODA: [q: string, e: number, mat: Material, cor: Ponto, vira: number, some?: [number, number, 1 | -1]][] = [['coracao', 0.27, 5, MUSCULO, -0.3], ['d46', 0.88, 0, DENTE, 0.6], ['cao-pele', 0.40, 7, PELO, 1.2], ['laranja', 0.25, 3, [1, 1, 1], 0.8], ['pe', 0.34, 6, PELE.pe, -1.1, [-0.80, -0.30, -1]], ['botao', 0.22, 0, NACAR, 0.3], ['busto', 0.36, 6, PELE.busto, 0.3, [-0.80, -0.22, 1]], ['patela', 2.4, 0, OSSO, 0.4], ['mao', 0.36, 6, PELE.mao, 2.2, [-0.80, -0.30, -1]]];
export function roda(l: Lugar, u: number, f: number): Cena {
  const larga = suave(u, 0, 0.35);
  return { luz: u, riscos: [], desenhos: RODA.map(([q, e, mat, cor, vira, faixa], i): Desenho => {
    const a = (i / RODA.length) * Math.PI * 2 + u * 2.6 + l.T * 0.08;
    const [rx, rz] = [Math.min(1.95 * l.e, l.vao * 0.86) * larga, 1.2 * larga];
    const p: Ponto = [l.p[0] + Math.cos(a) * rx, l.p[1] + Math.sin(a) * 0.36 * l.e * larga + Math.sin(i * 2.1 + l.T * 0.7) * 0.04, Math.sin(a) * -rz];
    const c: Ponto | undefined = q === 'd46' ? MOLAR : undefined;
    return { q, m: cadeia(move(...p), giraY(vira + Math.sin(l.T * 0.35 + i) * 0.45), giraX(0.12), giraZ(q === 'mao' ? Math.PI : 0), escala(e * 0.86 * l.e), c ? move(-c[0], -c[1], -c[2]) : escala(1)), mat, f, c, cor, faixa };
  }) };
}
