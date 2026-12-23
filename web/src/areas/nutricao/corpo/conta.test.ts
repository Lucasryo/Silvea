import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { acha, faixa, idade, imc, type Medidas } from './conta';
import { Corpo, mistura } from './forma';
import { abre, MEDIDAS, type Medida } from './malha';

const b = readFileSync(new URL('./medido.bin', import.meta.url));
const malha = abre(b.buffer.slice(b.byteOffset, b.byteOffset + b.length) as ArrayBuffer);
const c = new Corpo(malha);
const ela = { sexo: 0, idade: 34 };
const ele = { sexo: 1, idade: 41 };

/** Corta a pele com um plano deitado na altura da fita e mede o contorno, sem usar nada do que a conta usou. */
function corta(k: 'cintura' | 'quadril'): number {
  const V = c.fina();
  const y = c.volta(k).centro[1];
  const gira = malha.mascara.gira;
  const p: [number, number][] = [];
  for (let i = 0; i < malha.I.length; i++) {
    const [a, d] = [malha.I[i]!, malha.I[i % 3 === 2 ? i - 2 : i + 1]!];
    // Braço e mão passam na mesma altura e não entram na fita.
    if (malha.qual.slice(malha.de[a]!, malha.de[a + 1]!).some((q) => gira[q]! > 0.5)) continue;
    const [u, v] = [V[a * 3 + 1]! - y, V[d * 3 + 1]! - y];
    if (u > 0 === v > 0) continue;
    const t = u / (u - v);
    p.push([V[a * 3]! + (V[d * 3]! - V[a * 3]!) * t, V[a * 3 + 2]! + (V[d * 3 + 2]! - V[a * 3 + 2]!) * t]);
  }
  // Contorno convexo: a largura média em todas as direções vezes pi (Cauchy).
  let s = 0;
  for (let i = 0; i < 720; i++) {
    const a = (i / 720) * Math.PI;
    const l = p.map(([x, z]) => x * Math.cos(a) + z * Math.sin(a));
    s += Math.max(...l) - Math.min(...l);
  }
  return (s / 720) * Math.PI * 100;
}

describe('o corpo tem as medidas digitadas', () => {
  const casos: [string, typeof ela, Medidas][] = [
    ['só a cintura', ela, { cintura: 90 }],
    ['mulher de peso médio', ela, { peso: 68, altura: 162, cintura: 90, quadril: 102, braco: 30, panturrilha: 37 }],
    ['mulher magra', ela, { peso: 47, altura: 160, cintura: 64, quadril: 87, braco: 23, panturrilha: 31 }],
    ['mulher grande', ela, { peso: 118, altura: 165, cintura: 124, quadril: 136, braco: 42, panturrilha: 47 }],
    ['homem forte', ele, { peso: 92, altura: 180, cintura: 84, quadril: 102, braco: 40, panturrilha: 41 }],
    ['homem com barriga', ele, { peso: 96, altura: 172, cintura: 112, quadril: 104, braco: 33, panturrilha: 37 }],
    ['homem idoso', { sexo: 1, idade: 78 }, { peso: 61, altura: 166, cintura: 88, quadril: 94, braco: 26, panturrilha: 31 }],
    ['sexo não informado', { sexo: 0.5, idade: 30 }, { peso: 70, altura: 168, cintura: 80, quadril: 98 }],
  ];
  it.each(casos)('%s', (_, quem, m) => {
    const r = acha(c, m, quem);
    expect(r.limite).toEqual([]);
    for (const k of MEDIDAS) if (m[k]) expect(Math.abs(c.mede(k) - m[k]!), k).toBeLessThan(0.5);
    for (const k of ['cintura', 'quadril'] as const) if (m[k]) expect(Math.abs(corta(k) - m[k]!), `${k} cortada`).toBeLessThan(1);
    if (m.peso) expect(Math.abs(r.kg - m.peso)).toBeLessThan(1);
    if (m.altura) {
      const y = Array.from({ length: malha.n }, (_, i) => c.P[i * 3 + 1]!);
      expect(Math.max(...y) - Math.min(...y)).toBeCloseTo(m.altura / 100, 3);
    }
  });
  it('sem medida nenhuma ainda há um corpo, e número pela metade não mexe nele', () => {
    const a = acha(c, {}, ela).estado;
    expect(acha(c, { peso: 7, altura: 1, cintura: 9 }, ela).estado).toEqual(a);
  });
  it('mais peso é mais corpo onde ninguém mediu', () => {
    const v = [50, 65, 80, 95, 110].map((peso) => { acha(c, { peso, altura: 165 }, ela); return MEDIDAS.map((k) => c.mede(k)); });
    for (const [i] of MEDIDAS.entries()) for (let j = 1; j < v.length; j++) expect(v[j]![i]!).toBeGreaterThan(v[j - 1]![i]!);
  });
  it('a medida impossível para o desenho avisa, e não quebra', () => {
    expect(acha(c, { peso: 50, altura: 160, cintura: 200 }, ela).limite).toContain('cintura' satisfies Medida);
  });
  it('a meta herda o jeito do corpo de hoje', () => {
    const hoje = acha(c, { peso: 96, altura: 172, cintura: 112 }, ele).estado;
    const cintura = c.mede('cintura');
    const meta = acha(c, { peso: 84, altura: 172 }, ele, hoje).estado;
    expect(meta.aperta.cintura).toBe(hoje.aperta.cintura);
    expect(c.mede('cintura')).toBeLessThan(cintura);
    c.molda(mistura(hoje, meta, 0.5));
    expect(c.mede('cintura')).toBeLessThan(cintura);
  });
});
describe('números', () => {
  it('imc e faixa publicada', () => {
    expect(imc({ peso: 72, altura: 165 })).toBe(26.4);
    expect(imc({ peso: 72 })).toBeNull();
    expect(faixa(26.4)).toBe('de 25,0 a 29,9');
    expect(faixa(18.4)).toBe('abaixo de 18,5');
    expect(faixa(18.5)).toBe('de 18,5 a 24,9');
    expect(faixa(41)).toBe('40,0 ou mais');
  });
  it('idade no dia', () => {
    expect(idade('2008-12-22', '2026-12-21')).toBe(17);
    expect(idade('2008-12-21', '2026-12-21')).toBe(18);
    expect(idade(null, '2026-12-21')).toBeNull();
  });
});
