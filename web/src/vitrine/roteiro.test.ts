import { describe, expect, it } from 'vitest';
import pagina from '../../vitrine/index.html?raw';
import { conversa } from './contato';
import { gota } from './gota';
import { Fita, leitor, ordem, VAI } from './quadros';
import { atravessa, CLINICAS, inercia, janela, PARADA, resta, roda, tempo } from './roteiro';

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
  it('a gota só sai quando a peça já a cobre, e a luz dela se apaga aos poucos', () => {
    expect([resta(0), resta(1)]).toEqual([{ ve: 1, luz: 1 }, { ve: 0, luz: 0 }]);
    for (let f = 0; f < 1; f += 0.01) {
      if (!resta(f).ve) expect(janela(f, 0.4).ve).toBeGreaterThan(0.999);
      expect(resta(f).luz - resta(f + 0.01).luz).toBeLessThan(0.03);
    }
  });
  it('entre duas clínicas a gota nunca fica parada', () => {
    expect([atravessa(0), atravessa(0.5), atravessa(1)]).toEqual([0, 1, 0]);
    for (let t = 0; t < 0.1; t += 0.01) {
      expect(atravessa(t + 0.01) - atravessa(t)).toBeGreaterThan(0.04);
      expect(atravessa(1 - t - 0.01) - atravessa(1 - t)).toBeGreaterThan(0.03);
    }
  });
  it('na roda do mouse, a cena nunca para entre um clique e o outro', () => {
    let [mira, y, antes] = [0, 0, 0];
    for (let i = 0; i < 300; i++) {
      // Um clique de 100 pontos a cada 0,65 segundo, numa tela de 900: a pessoa que lê com calma.
      const scroll = 100 * (1 + Math.floor(i / 39));
      const puxa = 1 - Math.exp(-1 / 60 / inercia((scroll - y) / 900));
      mira += (scroll - mira) * puxa;
      y += (mira - y) * puxa;
      if (i > 40) expect(y - antes).toBeGreaterThan(0.3);
      expect(y - antes).toBeLessThan(8);
      antes = y;
    }
    // Quem rola depressa é atendido na hora.
    expect(inercia(1)).toBeLessThan(0.08);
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
  const peso = (id: number): number => (id % VAI) + 1;
  /** Quadros mais juntos no fim, como nas cenas em que a peça muda muito ali. */
  const lugar = (i: number, n: number): number => Math.sqrt(i / (n - 1));
  const pacote = (n: number): Uint8Array => {
    const o = ordem(n);
    const b = new Uint8Array(8 + o.length * 12 + o.reduce((t, i) => t + peso(i), 0));
    const v = new DataView(b.buffer);
    v.setUint32(0, 0x53513032);
    v.setUint32(4, o.length, true);
    let de = 8 + o.length * 12;
    o.forEach((i, k) => {
      v.setUint32(8 + k * 12, i, true);
      v.setUint32(12 + k * 12, peso(i), true);
      v.setFloat32(16 + k * 12, i < VAI ? lugar(i, n) : 0.5, true);
      b.fill(i % VAI, de, (de += peso(i)));
    });
    return b;
  };
  const vez = (): Promise<void> => new Promise((r) => setTimeout(r));
  const monta = (cabem?: number): { f: Fita<number>; placa: Set<string> } => {
    const placa = new Set<string>();
    return { placa, f: new Fita<number>('x', '', { abre: () => Promise.resolve(1), sobe: (k) => placa.add(k), desce: (k) => placa.delete(k) }, cabem) };
  };
  it('lê o pacote em qualquer picada, e os espaçados chegam primeiro', () => {
    for (const n of [36, 50]) {
      for (const passo of [1, 7, 5000]) {
        const veio: [number, number[]][] = [];
        const le = leitor((l) => expect(l).toHaveLength(2 * n - 1), (i, b) => veio.push([i, [...b]]));
        const p = pacote(n);
        for (let i = 0; i < p.length; i += passo) le(p.subarray(i, i + passo));
        expect(veio.map((x) => x[0])).toEqual(ordem(n));
        for (const [i, b] of veio) expect(b).toEqual(Array(peso(i)).fill(i % VAI));
        expect(veio.slice(0, 6).map((x) => x[0])).toEqual([0, 7, 14, 21, 28, 35]);
      }
    }
    expect(() => leitor(() => undefined, () => undefined)(new Uint8Array(99))).toThrow('quadros');
  });
  it('acha o ponto da cena entre quadros que não são igualmente espaçados, sem salto', () => {
    const { f } = monta();
    expect(f.acha(0.5)).toBe(0);
    f.poe(pacote(50));
    for (const i of [0, 1, 20, 49]) expect(f.acha(lugar(i, 50))).toBeCloseTo(i, 3);
    expect([f.acha(-1), f.acha(2)]).toEqual([0, 49]);
    let antes = 0;
    for (let u = 0; u <= 1; u += 0.001) {
      const x = f.acha(u);
      expect(x).toBeGreaterThanOrEqual(antes);
      antes = x;
    }
  });
  it('rolando devagar, a peça sempre anda: há caminho entre os dois vizinhos e a mistura nunca para', async () => {
    const { f } = monta();
    f.poe(pacote(36));
    for (let k = 0; k < 4; k++) {
      f.quer(3);
      await vez();
    }
    let antes = -1;
    for (let x = 3.01; x < 30; x += 0.01) {
      f.quer(x);
      if (Math.round(x * 100) % 10 === 0) await vez();
      const p = f.par(x)!;
      const onde = Number(p.a.slice(1)) + p.mix;
      expect(onde).toBeCloseTo(x, 6);
      expect(onde).toBeGreaterThan(antes);
      if (p.mix) expect(p.vai).toBe(`x${VAI + Math.floor(x)}`);
      expect(f.cheia(x)).toBe(true);
      antes = onde;
    }
  });
  it('em rede lenta, com só os espaçados à mão, a cena anda do mesmo jeito e nunca volta', async () => {
    const { f } = monta();
    const p = pacote(36);
    // Os espaçados e o primeiro par de quem vem pelo menu.
    const chega = 8 + 71 * 12 + [0, 7, 14, 21, 28, 35, 1, VAI].reduce((t, i) => t + peso(i), 0);
    f.poe(p.subarray(0, chega));
    expect([f.veio(0.5), f.veio(1.5), f.veio(9)]).toEqual([true, false, false]);
    let antes = 6;
    for (let x = 7.05; x < 34; x += 0.05) {
      f.quer(x);
      await vez();
      const q = f.par(x)!;
      const [a, b] = [Number(q.a.slice(1)), Number(q.b.slice(1))];
      expect(a + (b - a) * q.mix).toBeGreaterThan(antes);
      expect(q.vai).toBeUndefined();
      antes = a + (b - a) * q.mix;
    }
  });
  it('abre só os vizinhos e solta os distantes', async () => {
    const { f, placa } = monta(18);
    expect(f.par(3)).toBeNull();
    f.poe(pacote(36));
    f.quer(3.4);
    await vez();
    expect(f.par(3.4)).toMatchObject({ a: 'x3', b: 'x4' });
    for (let x = 3; x < 34; x += 0.5) {
      f.quer(x);
      await vez();
      const p = f.par(x)!;
      expect(placa.has(p.a) && placa.has(p.b)).toBe(true);
    }
    expect(placa.size).toBeLessThanOrEqual(28);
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
