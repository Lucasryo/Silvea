/** Regiões e órgãos do corpo. O modelo é o BodyParts3D: ver `ferramentas/modelo/ORIGEM.md`. */
import { semAcento } from '../nucleo/texto';
import type { Exame, Marca } from '../nucleo/tipos';

export type Ponto = [number, number, number];
export interface Orgao {
  /** Nome no modelo. */
  k: string;
  nome: string;
  cor: Ponto;
  achados: string[];
  /** Frase de exame normal. Só entra no texto se a pessoa marcar. */
  normal: string;
}
export const ORGAOS: Orgao[] = [
  { k: 'cerebro', nome: 'Cérebro', cor: [0.90, 0.70, 0.66], achados: ['Enxaqueca', 'Tontura', 'Esquecimento'], normal: 'Sem déficit neurológico focal.' },
  { k: 'tireoide', nome: 'Tireoide', cor: [0.85, 0.48, 0.36], achados: ['Nódulo', 'Aumentada', 'Dolorida'], normal: 'Tireoide de tamanho normal, sem nódulos à palpação.' },
  { k: 'pulmao', nome: 'Pulmões', cor: [0.92, 0.66, 0.62], achados: ['Chiado', 'Tosse', 'Falta de ar'], normal: 'Murmúrio vesicular presente, sem ruídos adventícios.' },
  { k: 'coracao', nome: 'Coração', cor: [0.80, 0.24, 0.21], achados: ['Palpitação', 'Sopro', 'Pressão alta'], normal: 'Ritmo regular em 2 tempos, bulhas normofonéticas, sem sopros.' },
  { k: 'figado', nome: 'Fígado', cor: [0.62, 0.28, 0.22], achados: ['Gordura', 'Aumentado', 'Dolorido'], normal: 'Fígado não palpável.' },
  { k: 'vesicula', nome: 'Vesícula', cor: [0.42, 0.62, 0.34], achados: ['Pedra', 'Cólica', 'Retirada'], normal: 'Sinal de Murphy negativo.' },
  { k: 'estomago', nome: 'Estômago', cor: [0.90, 0.58, 0.47], achados: ['Azia', 'Gastrite', 'Enjoo'], normal: 'Estômago sem dor à palpação.' },
  { k: 'baco', nome: 'Baço', cor: [0.55, 0.24, 0.34], achados: ['Aumentado', 'Dolorido'], normal: 'Baço não palpável.' },
  { k: 'pancreas', nome: 'Pâncreas', cor: [0.93, 0.70, 0.36], achados: ['Inflamado', 'Glicose alta'], normal: 'Sem dor à palpação profunda acima do umbigo.' },
  { k: 'rins', nome: 'Rins', cor: [0.68, 0.31, 0.25], achados: ['Pedra', 'Infecção', 'Dor ao toque'], normal: 'Sinal de Giordano negativo.' },
  { k: 'grosso', nome: 'Intestino grosso', cor: [0.87, 0.60, 0.50], achados: ['Preso', 'Solto', 'Gases'], normal: 'Abdome flácido, sem massas palpáveis.' },
  { k: 'fino', nome: 'Intestino fino', cor: [0.95, 0.75, 0.67], achados: ['Cólica', 'Sensibilidade a leite'], normal: 'Ruídos do intestino presentes.' },
  { k: 'bexiga', nome: 'Bexiga', cor: [0.95, 0.76, 0.34], achados: ['Ardência', 'Urgência', 'Infecção'], normal: 'Bexiga não palpável, sem dor no baixo ventre.' },
];
export const orgaoDe = (k: string): Orgao | undefined => ORGAOS.find((x) => x.k === k);
export const VASOS: { k: string; cor: Ponto }[] = [
  { k: 'arterias', cor: [0.8, 0.17, 0.15] },
  { k: 'veias', cor: [0.24, 0.39, 0.66] },
];

/** Para escolher sem o mouse. O lado direito do corpo é x negativo. */
type Toque = [nome: string, x: number, y: number, z: number, lado?: 1];
const REG: [string, Toque[]][] = [['Cabeça e pescoço', [['Testa', 0, 1.74, .1], ['Rosto', .035, 1.65, .1, 1], ['Garganta', 0, 1.53, .1], ['Nuca', 0, 1.60, -.12]]], ['Frente do tronco', [['Peito', .085, 1.37, .15, 1], ['Costela', .11, 1.22, .13, 1], ['Estômago', 0, 1.22, .16], ['Barriga', 0, 1.04, .15], ['Virilha', .075, .925, .13, 1]]], ['Costas', [['Entre os ombros', 0, 1.42, -.15], ['Meio', 0, 1.28, -.15], ['Lombar', .05, 1.09, -.15, 1], ['Glúteo', .08, .92, -.18, 1]]], ['Braços', [['Ombro', .19, 1.44, .05, 1], ['Cotovelo', .235, 1.165, -.08, 1], ['Punho', .27, .925, .06, 1], ['Mão', .295, .86, .07, 1]]], ['Pernas', [['Quadril', .18, .93, .01, 1], ['Coxa', .10, .70, .12, 1], ['Joelho', .085, .485, .08, 1], ['Panturrilha', .085, .33, -.12, 1], ['Tornozelo', .10, .10, .02, 1], ['Pé', .085, .04, .12, 1]]]];
export interface NaLista { nome: string; p: Ponto; temLado: boolean }
export const REGIOES: { grupo: string; itens: NaLista[] }[] = REG.map(([grupo, itens]) => ({
  grupo,
  itens: itens.map(([nome, x, y, z, l]) => ({ nome, p: [x, y, z], temLado: l === 1 })),
}));
export const doLado = (r: NaLista, lado: 'direito' | 'esquerdo'): Ponto => (r.temLado && lado === 'direito' ? [-r.p[0], r.p[1], r.p[2]] : r.p);

/** O nome do lugar tocado, do jeito que a pessoa fala. */
export function lugar(x: number, y: number, z: number): string {
  const a = Math.abs(x), L = x > 0, f = z > (y < 0.45 ? -0.02 : -0.004), o = L ? 'esquerdo' : 'direito', e = L ? 'esquerda' : 'direita';
  if (y < 1.36 && y > 0.70 && a > (y > 1.2 ? 0.164 + (y - 1.2) * 0.16 : 0.164 + Math.min(0.03, (1.2 - y) * 0.13))) return y > 1.21 ? `braço ${o}` : y > 1.13 ? `cotovelo ${o}` : y > 0.955 ? `antebraço ${o}` : y > 0.9 ? `punho ${o}` : `mão ${e}`;
  if (y > 1.575) return y > 1.76 ? 'topo da cabeça' : z < -0.035 ? (y < 1.67 ? 'nuca' : 'atrás da cabeça') : a > 0.058 ? `lado ${o} da cabeça` : y > 1.70 ? 'testa' : 'rosto'; if (y > 1.495 && a < 0.09) return f ? 'garganta' : 'nuca';
  if (a > 0.135 && y > 1.35) return `ombro ${o}`;
  if (y > 0.875) { const m = a < (f ? 0.045 : 0.032); if (f) return y > 1.45 ? `clavícula ${e}` : y > 1.27 ? (m ? 'centro do peito' : `peito, lado ${o}`) : y > 1.15 ? (m ? 'boca do estômago' : `costela ${e}`) : a > 0.125 ? `quadril ${o}` : y > 1.0 ? (m ? 'barriga' : `barriga, lado ${o}`) : m ? 'baixo ventre' : `virilha ${e}`; return y > 1.37 ? (m ? 'entre os ombros' : `trapézio ${o}`) : y > 1.18 ? (m ? 'meio das costas' : `costas, lado ${o}`) : y > 1.01 ? (m ? 'lombar' : `lombar, lado ${o}`) : m ? 'cóccix' : a > 0.145 ? `quadril ${o}` : `glúteo ${o}`; }
  return y > 0.55 ? (f ? `coxa ${e}` : `coxa ${e}, atrás`) : y > 0.43 ? (f ? `joelho ${o}` : `joelho ${o}, atrás`) : y > 0.13 ? (f ? `canela ${e}` : `panturrilha ${e}`) : y > 0.075 ? `tornozelo ${o}` : `pé ${o}`;
}

/** `joelho direito` vira região `joelho` e lado `direito`: é assim que o contrato guarda. */
export function separa(nome: string): { regiao: string; lado: 'direito' | 'esquerdo' | null } {
  const m = /\b(direit|esquerd)[oa]\b/.exec(nome);
  if (!m) return { regiao: nome, lado: null };
  const regiao = nome.replace(/^lado (?:direito|esquerdo) da /, 'lado da ').replace(/, lado (?:direito|esquerdo)/, '').replace(/ (?:direit|esquerd)[oa]\b/, '');
  return { regiao, lado: m[1] === 'direit' ? 'direito' : 'esquerdo' };
}
export const regiaoEm = (p: Ponto): ReturnType<typeof separa> => separa(lugar(...p));

const alta = (t: string): string => (t ? t[0]!.toUpperCase() + t.slice(1) : t);
export const nomeDaMarca = (m: Pick<Marca, 'regiao' | 'lado'>): string => alta(m.regiao) + (m.lado ? `, lado ${m.lado}` : '');
export const mesmoLugar = (a: Pick<Marca, 'regiao' | 'lado'>, b: Pick<Marca, 'regiao' | 'lado'>): boolean => semAcento(a.regiao) === semAcento(b.regiao) && a.lado === b.lado;

export const TIPOS = ['Aperta', 'Queima', 'Pontada', 'Formiga'];
/** O achado em palavras: "dor 6, aperta" na pessoa, "nódulo de 2 cm" no animal. */
export const dizMarca = (m: Marca): string => [m.forca === null ? '' : `dor ${m.forca}`, m.forca !== null && m.tipo === 'Dor' ? '' : m.tipo?.toLowerCase(), m.desde].filter(Boolean).join(', ');
export const corDaForca = (n: number | null): string => ((n ??= 0) < 3.5 ? '#F2A20C' : n < 6.5 ? '#E5701C' : '#D3331F');
export const textoDaForca = (n: number | null): string => ((n ??= 0) < 3.5 ? 'var(--forca-1, #A85800)' : n < 6.5 ? 'var(--forca-2, #B4430B)' : 'var(--forca-3, #B4232A)');

export const ESTADOS: Record<Exame[string]['e'], { nome: string; tom: 'feito' | 'atencao' | 'critico' }> = {
  ok: { nome: 'Sem alteração', tom: 'feito' },
  olho: { nome: 'Acompanhar', tom: 'atencao' },
  alt: { nome: 'Alterado', tom: 'critico' },
};
/** A frase que o exame de um órgão põe no texto. */
export function fraseDoOrgao(k: string, x: Exame[string]): string {
  const o = orgaoDe(k);
  if (!o) return '';
  return x.e === 'ok' ? o.normal : `${o.nome}: ${x.t.length ? x.t.join(', ').toLowerCase() : x.e === 'alt' ? 'alterado' : 'a acompanhar'}.`;
}
