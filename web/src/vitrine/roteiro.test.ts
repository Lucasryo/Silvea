import { describe, expect, it } from 'vitest';
import pagina from '../../vitrine/index.html?raw';
import { conversa } from './contato';
import { gota } from './gota';
import { Fita, leitor, ordem, TOTAL } from './quadros';
import { assenta, CLINICAS, janela, PARADA, roda, tempo } from './roteiro';

describe('o roteiro do site', () => {
  it('começa e termina cada capítulo na mesma gota, sem peça nenhuma', () => {
    for (const t of [0, 1]) expect(tempo(t)).toMatchObject({ f: 0, fora: 0 });
    expect(tempo(0.5)).toMatchObject({ f: 1, fora: 1 });
    expect(janela(0, 0.24)).toEqual({ raio: 0.24, redonda: 0, ve: 0 });
    expect(janela(1, 0.24).raio).toBeGreaterThan(1.7);
  });
  it('a janela só cresce enquanto a gota se abre', () => {
    let antes = 0;
    for (let f = 0; f <= 1; f += 0.05) {
      const { raio } = janela(f, 0.24);
      expect(raio).toBeGreaterThanOrEqual(antes);
      antes = raio;
    }
  });
  it('parado assenta num quadro inteiro, andando mistura os vizinhos', () => {
    expect(assenta(7.4, 0)).toBe(7);
    expect(assenta(7.4, 3)).toBeCloseTo(7.4);
  });
  it('a roda traz as dez, de trás para a frente, dentro da tela', () => {
    const r = roda([0, 0, 0], 1.15, 2.7, 4, 0.5);
    expect(new Set(r.map((x) => x.c)).size).toBe(10);
    r.forEach((x, i) => {
      expect(Math.abs(x.p[0])).toBeLessThan(2.7);
      if (i) expect(x.p[2]).toBeGreaterThanOrEqual(r[i - 1]!.p[2]);
    });
  });
  it('tem uma cena, um caminho e as imagens de cada clínica', () => {
    const arquivos = Object.keys(import.meta.glob(['./quadros/*.bin', './quadros/*.webp'], { query: '?url' }));
    for (const c of CLINICAS) {
      expect(pagina).toContain(`id="${c}" data-cena="${c}"`);
      expect(pagina).toContain(`<li><a href="#${c}">`);
      expect(PARADA[c]).toBeLessThanOrEqual(1);
      for (const f of [`${c}-g.bin`, `${c}-p.bin`, `${c}.webp`]) expect(arquivos).toContain(`./quadros/${f}`);
    }
  });
  it('credita os modelos e não mostra o sistema nem a entrada', () => {
    for (const x of ['Freddan755', 'dewa', 'Yury Misiyuk', 'Kayla Carter', 'kevinruiz', 'Alexander Antipov', 'mitch.harvey', 'IRevans', 'CC BY 4.0', 'modificados']) expect(pagina).toContain(x);
    for (const x of ['Entrar', 'IDDSI', '<img', '<video']) expect(pagina).not.toContain(x);
  });
});

describe('a fita de quadros', () => {
  const pacote = (n: number): Uint8Array => {
    const o = ordem(n);
    const b = new Uint8Array(8 + n * 8 + o.reduce((t, i) => t + i + 1, 0));
    const v = new DataView(b.buffer);
    v.setUint32(0, 0x53513031);
    v.setUint32(4, n, true);
    let de = 8 + n * 8;
    o.forEach((i, k) => {
      v.setUint32(8 + k * 8, i, true);
      v.setUint32(12 + k * 8, i + 1, true);
      b.fill(i, de, (de += i + 1));
    });
    return b;
  };
  it('lê o pacote em qualquer picada, e os espaçados chegam primeiro', () => {
    for (const passo of [1, 7, 5000]) {
      const veio: [number, number[]][] = [];
      const le = leitor((i, b) => veio.push([i, [...b]]));
      const p = pacote(TOTAL);
      for (let i = 0; i < p.length; i += passo) le(p.subarray(i, i + passo));
      expect(veio.map((x) => x[0])).toEqual(ordem());
      for (const [i, b] of veio) expect(b).toEqual(Array(i + 1).fill(i));
      expect(veio.slice(0, 6).map((x) => x[0])).toEqual([0, 7, 14, 21, 28, 35]);
    }
    expect(() => leitor(() => undefined)(new Uint8Array(99))).toThrow('quadros');
  });
  it('abre só os vizinhos, solta os distantes e nunca mistura quadros longe um do outro', async () => {
    const placa = new Set<string>();
    const f = new Fita<number>('x', '', { abre: () => Promise.resolve(1), sobe: (k) => placa.add(k), desce: (k) => placa.delete(k) }, 12);
    expect(f.par(3)).toBeNull();
    f.poe(Array.from({ length: TOTAL }, () => new Blob(['q'])));
    f.quer(3.4);
    await new Promise((r) => setTimeout(r));
    expect(f.par(3.4)).toMatchObject({ a: 'x3', b: 'x4' });
    expect(f.par(12)).toMatchObject({ mix: 0 });
    for (let x = 3; x < 34; x += 0.5) {
      f.quer(x);
      await new Promise((r) => setTimeout(r));
      const p = f.par(x)!;
      expect(placa.has(p.a) && placa.has(p.b)).toBe(true);
    }
    expect(placa.size).toBeLessThanOrEqual(15);
    f.solta();
    expect(placa.size).toBe(0);
  });
});

it('a gota nasce de conta, com normal de tamanho um e índice dentro da lista', () => {
  const m = gota(24);
  for (const i of m.I) expect(i).toBeLessThan(m.V.length / 7);
  for (let i = 0; i < m.V.length; i += 7) expect(Math.hypot(m.V[i + 3]!, m.V[i + 4]!, m.V[i + 5]!)).toBeCloseTo(1, 1);
});

it('a conversa já diz a clínica', () => {
  expect(decodeURIComponent(conversa('55', 'Odontologia'))).toContain('Minha clínica é de odontologia');
  expect(decodeURIComponent(conversa('55', null))).toContain('Quero ver a Silvea');
});
