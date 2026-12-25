import { describe, expect, it } from 'vitest';
import exemplos from '../../../servidor/crates/imagens/src/medidas.json';
import { daPaleta, deCor, dentroDaElipse, deRle, deSemPerda, faixa, limpa, valorEm, type Quadro } from './decodifica';
import { anterior, aproxima, chegouAgora, conta, diz, escura, frase, janelaDe, mapa, naLinha, naoAbre, paraImagem, paraTela, quanto, RETO, ritmo, tiposDe, type Olho } from './regra';
import type { Dados, NoTempo, Ponto, TipoMarca } from './tipos';

describe('medidas', () => {
  it('dá o mesmo que o servidor, com os mesmos exemplos', () => {
    for (const e of exemplos) {
      const r = conta(e.tipo as TipoMarca, e.dados as unknown as Dados, e.pontos as Ponto[]);
      expect(r?.unidade ?? null, e.caso).toBe(e.unidade);
      if (e.valor === null) expect(r, e.caso).toBeNull();
      else expect(r!.valor, e.caso).toBeCloseTo(e.valor, 3);
    }
  });
  it('fala como gente, e nunca inventa milímetro', () => {
    expect([diz(4.26, 'mm'), diz(98.4, 'mm'), diz(106.2, 'mm'), diz(42, 'graus'), diz(null, null)]).toEqual(['4,3 mm', '9,8 cm', '10,6 cm', '42 graus', 'sem escala']);
  });
  it('a frase da evolução diz o fato e o quanto era', () => {
    const m = { tipo: 'distancia' as const, nome: 'Rim direito', valor: 106, unidade: 'mm' as const };
    expect(frase(m, 'Rins e vias urinárias', '21/12/2026', { valor: 97, dia: '09/06/2026' })).toBe('Rins e vias urinárias de 21/12/2026: rim direito, 10,6 cm. Em 09/06/2026 media 9,7 cm.');
    expect(frase({ ...m, valor: null, unidade: null }, 'Joelho', '21/12/2026')).toContain('medida sem escala');
  });
  it('acha a mesma medida na visita de antes', () => {
    const p = (e: string, v: number): NoTempo['pontos'][number] => ({ marca_id: e, estudo_id: e, instancia_id: e, quadro: 0, feito_em: `2026-0${v}-01T00:00:00Z`, valor: v });
    const l: NoTempo[] = [{ nome: 'Rim direito', unidade: 'mm', pontos: [p('a', 1), p('b', 2)] }];
    expect(anterior(l, 'rim direito', 'mm', 'b')?.valor).toBe(1);
    expect(anterior(l, 'Rim direito', 'mm', 'a')).toBeUndefined();
    expect(anterior(l, 'Rim esquerdo', 'mm', 'b')).toBeUndefined();
  });
});

describe('onde a imagem está', () => {
  it('o ponto vai e volta em todo giro, espelho e esticão', () => {
    for (const giro of [0, 1, 2, 3] as const)
      for (const espelho of [false, true])
        for (const alto of [1, 1.7]) {
          const m = mapa({ zoom: 2.3, x: 31, y: -12, giro, espelho } satisfies Olho, 640, 480, alto, { w: 900, h: 500 });
          const [x, y] = paraImagem(m, paraTela(m, [123, 321]));
          expect(x).toBeCloseTo(123, 6);
          expect(y).toBeCloseTo(321, 6);
        }
  });
  it('inteira cabe na tela, e chegar perto não tira o dedo do lugar', () => {
    const t = { w: 800, h: 400 }, m = mapa(RETO, 640, 480, 1, t), a = paraTela(m, [0, 0]), b = paraTela(m, [640, 480]);
    expect(a[0]).toBeGreaterThanOrEqual(0);
    expect(a[1]).toBeCloseTo(0);
    expect(b[1]).toBeCloseTo(400);
    const dedo: Ponto = [210, 77], antes = paraImagem(m, dedo);
    const depois = paraImagem(mapa(aproxima(RETO, 3, dedo, t), 640, 480, 1, t), dedo);
    expect(depois[0]).toBeCloseTo(antes[0], 6);
    expect(depois[1]).toBeCloseTo(antes[1], 6);
  });
  it('as visitas seguem o tempo sem ficar uma em cima da outra', () => {
    const p = naLinha(['2026-12-21', '2026-12-20', '2024-01-01'], 0.2);
    expect(p[2]).toBe(0);
    expect(p[0]).toBeCloseTo(1);
    expect(p[0]! - p[1]!).toBeGreaterThanOrEqual(0.2);
    expect(p[1]).toBeGreaterThan(0.7);
    expect(naLinha([], 0.1)).toEqual([]);
  });
});

describe('dos bytes ao ponto', () => {
  it('RLE de 16 bits volta com o byte leve na frente', () => {
    // Dois trechos: os pesados (1, 1, 2) e os leves (10, 20, 30).
    const alto = [2, 64, 68, ...Array<number>(13).fill(0)], b = new Uint8Array(64 + 8);
    new Uint32Array(b.buffer, 0, 16).set(alto);
    b.set([255, 1, 0, 2], 64);
    b.set([2, 10, 20, 30], 68);
    expect([...new Uint16Array(deRle(b, 3, 1, 2).buffer)]).toEqual([266, 276, 542]);
  });
  it('RLE torto ou que promete demais não estoura', () => {
    expect(() => deRle(new Uint8Array(10), 4, 1, 1)).toThrow('rle');
    const b = new Uint8Array(66);
    new Uint32Array(b.buffer, 0, 2).set([1, 64]);
    b.set([127, 9], 64);
    expect([...deRle(b, 4, 1, 1)]).toEqual([9, 0, 0, 0]);
  });
  it('JPEG sem perda: um degrau de 12 bits', () => {
    // 2 x 2, previsor 1. Uma tabela só: diferença de 0 bits é "0", de 3 bits é "10".
    const j = Uint8Array.from([0xff, 0xd8, 0xff, 0xc3, 0, 11, 12, 0, 2, 0, 2, 1, 1, 0x11, 0, 0xff, 0xc4, 0, 21, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 0xff, 0xda, 0, 8, 1, 1, 0, 1, 0, 0, 0b01011001, 0b00101111, 0xff, 0xd9]);
    const r = deSemPerda(j);
    // Os bits são 0, 10 110, 0, 10 010: +0 sobre o meio (2048), +6, de novo +0 sobre o de cima, e -5 sobre o vizinho.
    expect([r.w, r.h, r.bits]).toEqual([2, 2, 12]);
    expect([...new Uint16Array(r.dados.buffer)]).toEqual([2048, 2054, 2048, 2043]);
  });
  it('JPEG sem perda cortado ou enorme é recusado', () => {
    expect(() => deSemPerda(Uint8Array.from([0xff, 0xd8, 0xff]))).toThrow('jpeg');
    const grande = Uint8Array.from([0xff, 0xd8, 0xff, 0xc3, 0, 11, 16, 0xff, 0xff, 0xff, 0xff, 1, 1, 0x11, 0, 0xff, 0xda, 0, 8, 1, 1, 0, 1, 0, 0]);
    expect(() => deSemPerda(grande)).toThrow('jpeg');
  });
  it('cores: RGB em planos, YBR cheio e pela metade, paleta', () => {
    const d = { linhas: 1, colunas: 2 };
    expect([...deCor(Uint8Array.from([1, 2, 3, 4, 5, 6]), { ...d, foto: 'RGB', planar: true })]).toEqual([1, 3, 5, 255, 2, 4, 6, 255]);
    expect([...deCor(Uint8Array.from([100, 128, 128, 76, 85, 255]), { ...d, foto: 'YBR_FULL' })].slice(0, 5)).toEqual([100, 100, 100, 255, 254]);
    expect([...deCor(Uint8Array.from([50, 60, 128, 128]), { ...d, foto: 'YBR_FULL_422' })]).toEqual([50, 50, 50, 255, 60, 60, 60, 255]);
    const cor = (v: number): Uint8Array => Uint8Array.from([0, v, 0, v + 1]);
    expect([...daPaleta(Uint8Array.from([0, 9]), { ...d, bits: 8, paleta: { conta: 2, primeiro: 0, bits: 16, onde: [] } }, [cor(10), cor(20), cor(30)])]).toEqual([10, 20, 30, 255, 11, 21, 31, 255]);
  });
  it('com sinal, com bits sobrando e com reta: o valor é o do aparelho', () => {
    const d: Dados = { linhas: 1, colunas: 2, bits: 16, guardados: 12, alto: 11, sinal: true, vezes: 2, mais: -10 };
    const b = limpa(new Uint8Array(Uint16Array.from([0xf005, 0x0fff]).buffer), d);
    const q: Quadro = { w: 2, h: 1, tipo: 'cinza', bytes: 2, dados: b };
    expect([valorEm(q, d, 0), valorEm(q, d, 1)]).toEqual([0, -12]);
  });
  it('média só do que está dentro da elipse', () => {
    const q: Quadro = { w: 20, h: 20, tipo: 'cinza', bytes: 1, dados: new Uint8Array(400).fill(50) };
    q.dados = (q.dados as Uint8Array).map((v, i) => (i % 20 < 10 ? v : 250));
    expect(dentroDaElipse(q, {}, [1, 4], [9, 16])).toEqual({ media: 50, desvio: 0 });
    expect(dentroDaElipse(q, {}, [1, 4], [1.5, 16])).toBeNull();
    expect(faixa(q, {})).toEqual([50, 250]);
  });
});

describe('o que a tela diz', () => {
  it('janela do aparelho primeiro, negativo reconhecido, ritmo honesto', () => {
    expect(janelaDe({ bits: 16, janelas: [[40, 400]] }, [0, 9])).toEqual({ c: 40, l: 400 });
    expect(janelaDe({ bits: 16 }, [100, 300])).toEqual({ c: 200, l: 200 });
    expect(janelaDe({ bits: 8 }, null)).toEqual({ c: 127.5, l: 255 });
    expect([escura({ foto: 'MONOCHROME1' }), escura({ foto: 'MONOCHROME2' }), escura({ foto: 'MONOCHROME1', avesso: true })]).toEqual([true, false, false]);
    expect([ritmo({ ms: 40 }).dele, ritmo({}).dele]).toEqual([true, false]);
  });
  it('o que não abre ganha explicação, e o que abre não', () => {
    const i = (sintaxe: string): string => naoAbre({ formato: 'dicom', dados: { sintaxe, pixels: [0, 9], bits: 8 } });
    expect(i('1.2.840.10008.1.2.1')).toBe('');
    expect(i('1.2.840.10008.1.2.4.90')).toContain('JPEG 2000');
    expect(i('1.2.840.10008.1.2.4.103')).toContain('vídeo');
    expect(naoAbre({ formato: 'pdf', dados: {} })).toBe('');
    expect(naoAbre({ formato: 'dicom', dados: { sintaxe: '1.2.840.10008.1.2.1' } })).toContain('não traz imagem');
  });
});

describe('a lista', () => {
  it('cada profissão vê só os exames dela, e o mais comum primeiro', () => {
    expect(tiposDe(['veterinaria'])[0]).toEqual(['US', 'Ultrassom']);
    expect(tiposDe(['veterinaria']).map((t) => t[0])).not.toContain('MG');
    expect(tiposDe(['odonto']).map((t) => t[0])).toEqual(['PX', 'IO', 'CT']);
    expect(tiposDe(['medica']).map((t) => t[0])).not.toContain('PX');
    expect(tiposDe(['fisioterapia', 'medica'])).toHaveLength(8);
  });
  it('exame antigo que chegou hoje não é de agora', () => {
    const agora = Date.parse('2026-12-21T13:20:00Z'), chegou_em = '2026-12-21T13:18:00Z';
    expect(chegouAgora({ chegou_em, feito_em: '2026-12-21T13:16:00Z' }, agora)).toBe(true);
    expect(chegouAgora({ chegou_em, feito_em: '2025-08-18T14:05:00Z' }, agora)).toBe(false);
    expect(chegouAgora({ chegou_em: '2026-12-21T12:00:00Z', feito_em: '2026-12-21T12:00:00Z' }, agora)).toBe(false);
  });
  it('filme se conta em quadros, e várias imagens em imagens', () => {
    expect([quanto({ imagens: 1, quadros: 1 }), quanto({ imagens: 1, quadros: 48 }), quanto({ imagens: 2, quadros: 49 })]).toEqual(['1 imagem', '48 quadros', '2 imagens']);
  });
});
