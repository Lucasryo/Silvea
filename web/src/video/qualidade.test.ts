import { describe, expect, it } from 'vitest';
import { DEGRAUS, encolhe, Escada, SO_VOZ, type Medida } from './qualidade';

const boa: Medida = { cabe: 3_000_000, perda: 0, volta: 0.05 };
const ruim: Medida = { cabe: 80_000, perda: 0.15, volta: 0.4 };
const vezes = (e: Escada, m: Medida, n: number): number => {
  for (let i = 0; i < n; i++) e.passo(m);
  return e.degrau;
};

describe('escada da imagem', () => {
  it('sobe devagar com rede boa e para no alto', () => {
    const e = new Escada();
    expect(vezes(e, boa, 4)).toBe(1);
    expect(vezes(e, boa, 1)).toBe(0);
    expect(vezes(e, boa, 50)).toBe(0);
  });
  it('desce até ficar só a voz e não passa disso', () => {
    const e = new Escada();
    expect(vezes(e, ruim, 1)).toBe(1);
    expect(vezes(e, ruim, 1)).toBe(2);
    expect(vezes(e, ruim, 20)).toBe(SO_VOZ);
  });
  it('uma medida péssima desce na hora', () => expect(new Escada().passo({ cabe: null, perda: 0.5, volta: 0.1 })).toBe(2));
  it('sem saber quanto cabe, decide pela perda', () => {
    const e = new Escada(2);
    expect(vezes(e, { cabe: null, perda: 0, volta: 0.1 }, 5)).toBe(1);
  });
  it('subiu e caiu: espera mais antes de tentar outra vez', () => {
    const e = new Escada(2);
    vezes(e, boa, 5);
    expect(vezes(e, ruim, 2)).toBe(2);
    expect(vezes(e, boa, 9)).toBe(2);
    expect(vezes(e, boa, 1)).toBe(1);
  });
  it('a volta da voz sozinha também acontece', () => expect(vezes(new Escada(SO_VOZ), { cabe: 90_000, perda: 0, volta: 0.1 }, 5)).toBe(2));
  it('encolhe a câmera sem nunca esticar', () => {
    expect(encolhe(720, DEGRAUS[1]!)).toBe(2);
    expect(encolhe(180, DEGRAUS[1]!)).toBe(1);
    expect(encolhe(720, DEGRAUS[SO_VOZ]!)).toBe(1);
  });
});
