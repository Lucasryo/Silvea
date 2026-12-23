import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { centimetros, ESCORE, escreveTipo, faixa, fraseDoAchado, leTipo, LUGARES, ORGAOS, pontoDaRegiao, PONTOS, porteDe, regiaoDe, regioesDe, TIPOS, type Achado } from './dados';
import { arruma } from './etiquetas';
import { agora, ajustaPorte, deforma, mistura, monta, naBase, perto, type Esp3d, type Parte } from './modelo';

const le = (esp: Esp3d, p: Parte) => {
  const b = readFileSync(new URL(`./modelo/${esp}-${p}.bin`, import.meta.url));
  return monta(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer);
};
const marca = (m: Partial<Achado>): Achado => ({ id: 'a', regiao: 'joelho', lado: 'esquerdo', tipo: null, forca: null, desde: null, nota: null, ...m });

describe.each(['cao', 'gato'] as const)('%s', (esp) => {
  const pele = le(esp, 'pele').get('pele')!;
  it('traz pele, olhos, focinho, ossos e os oito órgãos', () => {
    expect([...le(esp, 'pele').keys()]).toEqual(['pele', 'nariz', 'olhos']);
    expect([...le(esp, 'orgaos').keys()].sort()).toEqual(ORGAOS.map((o) => o.k).sort());
    expect(le(esp, 'ossos').has('ossos')).toBe(true);
  });
  it('a pele não rasga em nota nenhuma', () => {
    for (const n of [1, 2, 5, 8, 9]) {
      deforma(pele, n, 0, esp);
      expect(pele.V.every(Number.isFinite)).toBe(true);
      let pior = 0;
      for (let i = 0; i < pele.I.length; i += 3) for (const [a, b] of [[0, 1], [1, 2], [2, 0]] as const) pior = Math.max(pior, Math.hypot(...[0, 1, 2].map((k) => pele.V[pele.I[i + a]! * 7 + k]! - pele.V[pele.I[i + b]! * 7 + k]!)));
      expect(pior).toBeLessThan(0.12);
    }
  });
  it('engorda na barriga a cada nota', () => {
    const i = perto(pele, [0.09, esp === 'cao' ? 0.52 : 0.38, -0.14]);
    const larguras = [1, 3, 5, 7, 9].map((n) => (deforma(pele, n, 0, esp), agora(pele, i)[0]));
    expect(larguras).toEqual([...larguras].sort((a, b) => a - b));
    expect(larguras[4]! - larguras[0]!).toBeGreaterThan(0.03);
  });
  it('os órgãos ficam dentro da pele, do magro ao gordo', () => {
    const o = le(esp, 'orgaos');
    const cx = (m: { V: Float32Array }, z: number) => { let x = 0; let lo = 9; let hi = 0; for (let i = 0; i < m.V.length; i += 7) if (Math.abs(m.V[i + 2]! - z) < 0.02) { x = Math.max(x, Math.abs(m.V[i]!)); lo = Math.min(lo, m.V[i + 1]!); hi = Math.max(hi, m.V[i + 1]!); } return { x, lo, hi }; };
    for (const n of [1, 5, 9]) {
      deforma(pele, n, 0, esp);
      for (const [k, m] of o) {
        deforma(m, n, 0, esp, true);
        const a = cx(m, m.centro[2]);
        const b = cx(pele, m.centro[2]);
        expect(a.x, `${k} na nota ${n}`).toBeLessThan(b.x);
        expect(a.hi, `${k} na nota ${n}`).toBeLessThan(b.hi);
      }
    }
  });
  it('toda região da lista tem ponto que cai nela mesma', () => {
    for (const l of LUGARES[esp]) {
      const lado = l[2] ? null : 'direito';
      const p = naBase(pele, perto(pele, pontoDaRegiao(esp, l[0], lado)!));
      expect(regiaoDe(esp, p).regiao, l[0]).toBe(l[0]);
      if (lado) expect(regiaoDe(esp, p).lado, l[0]).toBe('direito');
    }
  });
  it('direito é x negativo, como no corpo humano', () => {
    expect(regiaoDe(esp, [-0.09, 0.4, -0.27]).lado).toBe('direito');
    expect(regiaoDe(esp, [0.09, 0.4, -0.27]).lado).toBe('esquerdo');
  });
  it('coração e baço para a esquerda, fígado para a direita', () => {
    const o = le(esp, 'orgaos');
    expect(o.get('coracao')!.centro[0]).toBeGreaterThan(0);
    expect(o.get('baco')!.centro[0]).toBeGreaterThan(0);
    expect(o.get('rins')!.min[0]).toBeLessThan(0);
  });
  it('todo ponto de exame tem fonte e fica encostado na pele', () => {
    for (const p of PONTOS[esp]) {
      expect(p.fontes.length).toBeGreaterThan(0);
      const q = naBase(pele, perto(pele, p.p));
      expect(Math.hypot(...q.map((v, i) => v - p.p[i]!)), p.k).toBeLessThan(0.05);
    }
  });
  it('nove notas, com o que se vê e o que se sente', () => {
    expect(ESCORE[esp]).toHaveLength(9);
    expect(faixa(esp, 5)).toBe('Ideal');
    expect(faixa(esp, 8)).toBe('Acima do ideal');
  });
});

it('a mistura soma um, ou zero na nota 5', () => {
  expect(mistura(5)).toEqual([0, 0, 0, 0]);
  expect(mistura(1)).toEqual([1, 0, 0, 0]);
  expect(mistura(8)).toEqual([0, 0, 0.5, 0.5]);
  expect(mistura(12)).toEqual([0, 0, 0, 1]);
});
it('porte pequeno abaixa o animal, e o gato não tem porte', () => {
  expect(ajustaPorte([0, 0.9, 0], -1, 'cao')[1]).toBeLessThan(0.8);
  expect(ajustaPorte([0, 0.9, 0], 1, 'cao')[1]).toBeGreaterThan(0.9);
  expect(ajustaPorte([0, 0.9, 0], -1, 'gato')).toEqual([0, 0.9, 0]);
  expect([porteDe('pequeno'), porteDe('Mini'), porteDe(null), porteDe('grande'), porteDe('gigante')]).toEqual([-1, -1, 0, 1, 1]);
});
it('o tipo guardado volta igual', () => {
  for (const t of TIPOS) for (const x of t.mais === 'tamanho' ? ['', '2,5'] : t.mais === 'quanto' ? ['', 'leve', 'moderada', 'forte'] : ['']) expect(leTipo(escreveTipo(t.k, x))).toEqual({ k: t.k, mais: x });
  expect(leTipo('Queima')).toEqual({ k: null, mais: '' });
});
it('mede nódulo em centímetros', () => {
  expect(centimetros('2.5')).toBe('2,5');
  expect(centimetros('0')).toBeNull();
  expect(centimetros('grande')).toBeNull();
  expect(centimetros('')).toBeNull();
});
it('a frase só fala de dor quando é dor', () => {
  expect(fraseDoAchado(marca({ tipo: 'Dor', forca: 6, desde: 'há 1 semana' }))).toBe('Joelho, lado esquerdo: dor 6 de 10, há 1 semana');
  expect(fraseDoAchado(marca({ tipo: 'Nódulo de 2,5 cm' }))).toBe('Joelho, lado esquerdo: nódulo de 2,5 cm');
});
it('espécie sem desenho tem lista, e a desconhecida também', () => {
  for (const e of ['ave', 'coelho', 'roedor', 'reptil', 'cavalo', 'bovino', 'outro', 'lhama']) expect(regioesDe(e).flatMap((g) => g.itens).length).toBeGreaterThan(5);
  expect(regioesDe('cavalo').flatMap((g) => g.itens).find((i) => i.nome === 'dorso')?.temLado).toBe(false);
});
it('etiqueta não cobre etiqueta nem sai da tela', () => {
  const l = Array.from({ length: 9 }, (_, i) => ({ id: String(i), nome: 'x', tipo: '', px: 300, py: i * 20, frente: i % 2 === 0 }));
  const r = arruma(l, 360, 380);
  expect(r).toHaveLength(4);
  for (const a of r) {
    expect(a.x).toBeGreaterThanOrEqual(0);
    expect(a.x + a.w).toBeLessThanOrEqual(360);
    for (const b of r) if (a !== b && a.y === b.y) expect(Math.abs(a.x - b.x)).toBeGreaterThanOrEqual(a.w);
  }
});
