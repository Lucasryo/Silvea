import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { doLado, fraseDoOrgao, lugar, nomeDaMarca, ORGAOS, regiaoEm, REGIOES, separa, type Ponto } from './dados';
import { FRAG } from './sombreador';
import { abreModelo, bate, encosta, meio } from './malha';
import { giraX, giraY, move, mul, poe, volta } from './matriz';

const arq = (n: string): string => fileURLToPath(new URL(`./modelo/${n}.bin`, import.meta.url));
const abre = (n: string) => {
  const b = readFileSync(arq(n));
  return abreModelo(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer);
};

it('o desenho da pele conhece as marcas, o nível e o toque', () => {
  for (const u of ['uS', 'uI', 'uNivel', 'uRaio', 'uVe']) expect(FRAG).toContain(u);
});

describe('nomes', () => {
  it('separa a região do lado', () => {
    expect(separa('joelho direito')).toEqual({ regiao: 'joelho', lado: 'direito' });
    expect(separa('lombar, lado esquerdo')).toEqual({ regiao: 'lombar', lado: 'esquerdo' });
    expect(separa('coxa direita, atrás')).toEqual({ regiao: 'coxa, atrás', lado: 'direito' });
    expect(separa('lado esquerdo da cabeça')).toEqual({ regiao: 'lado da cabeça', lado: 'esquerdo' });
    expect(separa('nuca')).toEqual({ regiao: 'nuca', lado: null });
    expect(nomeDaMarca({ regiao: 'lombar', lado: 'direito' })).toBe('Lombar, lado direito');
  });
  it('o direito do paciente é x negativo', () => {
    expect(lugar(-0.085, 0.485, 0.08)).toBe('joelho direito');
  });
  it('frase do órgão', () => {
    expect(fraseDoOrgao('estomago', { e: 'olho', t: ['Azia', 'Enjoo'] })).toBe('Estômago: azia, enjoo.');
    expect(fraseDoOrgao('rins', { e: 'ok', t: [] })).toBe('Sinal de Giordano negativo.');
  });
});

it('girar e voltar dá no mesmo ponto', () => {
  const m = mul(move(0.2, -1, -4), mul(giraX(0.3), giraY(1.1)));
  const p: Ponto = [0.1, 1.2, -0.3];
  const q = poe(m, ...p);
  volta(m, q[0], q[1], q[2]).forEach((v, i) => expect(v).toBeCloseTo(p[i]!, 5));
});

describe.skipIf(!existsSync(arq('pele')))('modelo de verdade', () => {
  const pele = abre('pele').get('pele')!;
  it('é uma pessoa em pé, em metros, e fechada', () => {
    expect(pele.min[1]).toBeCloseTo(0, 1);
    expect(pele.max[1]).toBeGreaterThan(1.6);
    expect(pele.I.reduce((a, b) => Math.max(a, b), 0)).toBe(pele.V.length / 7 - 1);
  });
  it('o raio de frente acha o peito e o de lado passa direto', () => {
    const t = bate(pele, [0.001, 1.35, 4], [1e-9, 1e-9, -1]);
    expect(regiaoEm([0, 1.35, 4 - t]).regiao).toContain('peito');
    expect(bate(pele, [2, 1.35, 4], [1e-9, 1e-9, -1])).toBe(0);
  });
  it('toda região da lista cai na pele, do lado certo', () => {
    for (const g of REGIOES) {
      for (const r of g.itens) {
        for (const lado of ['direito', 'esquerdo'] as const) {
          const e = encosta(pele, doLado(r, lado));
          if (r.temLado) expect([lado, null], r.nome).toContain(regiaoEm(e).lado);
        }
      }
    }
  });
  it('região sem ponto guardado vai para o meio dela mesma', () => {
    for (const alvo of [{ regiao: 'lombar', lado: 'direito' }, { regiao: 'joelho', lado: 'esquerdo' }, { regiao: 'ombro', lado: 'direito' }, { regiao: 'mão', lado: 'direito' }]) {
      const p = meio(pele, (q) => {
        const x = regiaoEm(q);
        return x.regiao === alvo.regiao && x.lado === alvo.lado;
      });
      expect(regiaoEm(p!)).toEqual(alvo);
    }
    expect(meio(pele, () => false)).toBeNull();
  });
  it('tem todos os órgãos da lista', () => {
    const o = abre('orgaos');
    for (const x of ORGAOS) expect(o.has(x.k), x.k).toBe(true);
  });
});
