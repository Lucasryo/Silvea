/**
 * A imagem desce quando a rede aperta e sobe quando folga. O navegador já se ajusta dentro de cada degrau; o que ele não
 * faz é largar a imagem para salvar a voz, e isso é o que mais importa numa consulta.
 */
export interface Degrau { altura: number; fps: number; bps: number }
export const DEGRAUS: Degrau[] = [
  { altura: 720, fps: 30, bps: 1_600_000 },
  { altura: 360, fps: 24, bps: 500_000 },
  { altura: 180, fps: 15, bps: 150_000 },
  // Só a voz.
  { altura: 0, fps: 0, bps: 0 },
];
export const SO_VOZ = DEGRAUS.length - 1;

/** Uma medida a cada dois segundos. `cabe` é nulo onde o navegador não conta quanto a rede aguenta. */
export interface Medida { cabe: number | null; perda: number; volta: number }

const RUINS = 2;
const BOAS = 5;
/** Subiu e caiu logo: espera o dobro antes de tentar de novo, até este tanto. */
const TETO = 60;

export class Escada {
  degrau: number;
  #ruins = 0;
  #boas = 0;
  #pede = BOAS;
  #desdeSubida = Infinity;
  constructor(comeca = 1) {
    this.degrau = comeca;
  }
  passo(m: Medida): number {
    const d = DEGRAUS[this.degrau]!;
    this.#desdeSubida++;
    const pessima = m.perda > 0.3;
    const ruim = pessima || m.perda > 0.1 || m.volta > 1.2 || (m.cabe !== null && m.cabe < d.bps * 0.6);
    const boa = m.perda < 0.03 && m.volta < 0.6 && (m.cabe === null || m.cabe >= d.bps);
    this.#ruins = ruim ? this.#ruins + (pessima ? RUINS : 1) : 0;
    this.#boas = boa ? this.#boas + 1 : 0;
    if (this.#ruins >= RUINS && this.degrau < SO_VOZ) {
      this.#pede = this.#desdeSubida < 8 ? Math.min(TETO, this.#pede * 2) : BOAS;
      this.degrau++;
      this.#ruins = this.#boas = 0;
    } else if (this.#boas >= this.#pede && this.degrau > 0) {
      this.degrau--;
      this.#desdeSubida = this.#ruins = this.#boas = 0;
    }
    return this.degrau;
  }
}

/** Quanto o navegador precisa encolher a câmera para caber no degrau. Nunca aumenta. */
export const encolhe = (altura: number, d: Degrau): number => (d.altura && altura > d.altura ? altura / d.altura : 1);
