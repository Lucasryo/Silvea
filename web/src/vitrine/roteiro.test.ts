import { describe, expect, it } from 'vitest';
import pagina from '../../vitrine/index.html?raw';
import { conversa } from './contato';
import { rodela, alisa, gota, pontoDoFio } from './pecas';
import { capitulo, CLINICAS, roda, tempo, type Lugar } from './roteiro';

const lugar: Lugar = { p: [1, 0, 0], e: 1, lado: 1, T: 4, mx: 0.3, my: -0.2, vao: 2.7 };

describe('o roteiro do site', () => {
  it('começa e termina cada capítulo na mesma gota, sem peça nenhuma', () => {
    for (const t of [0, 1]) expect(tempo(t)).toMatchObject({ f: 0, fora: 0 });
    expect(tempo(0.5)).toMatchObject({ f: 1, fora: 1 });
  });
  it('desenha as dez clínicas em qualquer ponto, sem conta quebrada', () => {
    for (const c of CLINICAS) {
      for (let u = 0; u <= 1; u += 0.05) {
        const { desenhos, riscos } = capitulo(c, lugar, u, 1);
        expect(desenhos.length).toBeGreaterThan(0);
        for (const d of desenhos) expect([...d.m, d.f, d.ve ?? 1, d.pulso ?? 0].every(Number.isFinite)).toBe(true);
        for (const r of riscos) expect([...r.a, ...r.b, ...r.tom].every(Number.isFinite)).toBe(true);
      }
    }
    expect(roda(lugar, 0.5, 1).desenhos.length).toBe(9);
  });
  it('guarda o dourado para a marca: nenhuma peça é feita de âmbar nem tem luz âmbar', () => {
    const cenas = CLINICAS.flatMap((c) => [0.1, 0.35, 0.5, 0.7, 0.9].map((u) => capitulo(c, lugar, u, 1)));
    for (const { desenhos, riscos } of [...cenas, roda(lugar, 0.5, 1)]) {
      for (const d of desenhos) expect(d.mat).not.toBe(1);
      for (const r of riscos) expect(r.tom[2]).toBeGreaterThan(r.tom[0]);
    }
  });
  it('tem uma cena e um caminho para cada clínica na página', () => {
    for (const c of CLINICAS) {
      expect(pagina).toContain(`id="${c}" data-cena="${c}"`);
      expect(pagina).toContain(`<li><a href="#${c}">`);
    }
  });
  it('credita os modelos e não mostra o sistema nem a entrada', () => {
    expect(pagina).toContain('BodyParts3D');
    expect(pagina).toContain('CC BY-SA 2.1 JP');
    for (const x of ['Entrar', 'IDDSI', '<img', '<video']) expect(pagina).not.toContain(x);
  });
});

describe('as peças que nascem de conta', () => {
  it('têm normal de tamanho um e índice dentro da lista', () => {
    for (const m of [gota(24), rodela(-0.3, 0.2), alisa(gota(12))]) {
      const n = m.V.length / 7;
      for (const i of m.I) expect(i).toBeLessThan(n);
      expect([...m.V].every(Number.isFinite)).toBe(true);
    }
  });
  it('o fio se solta por inteiro: no fim é uma linha de ponta a ponta', () => {
    expect(pontoDoFio(0, 1, 0, 8)[0]).toBeCloseTo(-4);
    expect(pontoDoFio(1, 1, 0, 8)[0]).toBeCloseTo(4);
  });
});

it('a conversa já diz a clínica', () => {
  expect(decodeURIComponent(conversa('55', 'Odontologia'))).toContain('Minha clínica é de odontologia');
  expect(decodeURIComponent(conversa('55', null))).toContain('Quero ver a Silvea');
});
