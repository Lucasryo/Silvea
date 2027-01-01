import { describe, expect, it } from 'vitest';
import { daCamera, medida, reduz } from './reduz';

const letras = (t: string): number[] => [...t].map((c) => c.charCodeAt(0));
const jfif = [0xff, 0xe0, 0, 16, ...letras('JFIF'), 0, 1, 1, 0, 0, 1, 0, 1, 0, 0];
const exif = [0xff, 0xe1, 0, 20, ...letras('Exif'), 0, 0, ...Array<number>(12).fill(0)];
const fim = [0xff, 0xda, 0, 8, ...Array<number>(20).fill(0)];
const jpg = (...p: number[][]): Uint8Array => new Uint8Array([0xff, 0xd8, ...p.flat(), ...fim]);

describe('o que se reduz', () => {
  it('só a foto que saiu de uma câmera', () => {
    expect(daCamera(jpg(exif))).toBe(true);
    expect(daCamera(jpg(jfif, exif))).toBe(true);
    expect(daCamera(jpg(jfif))).toBe(false);
    expect(daCamera(new Uint8Array(letras('%PDF-1.7 Exif Exif')))).toBe(false);
    expect(daCamera(new Uint8Array(letras('\x89PNG\r\n\x1a\n Exif')))).toBe(false);
  });
  it('mantém a proporção e nunca estica', () => {
    expect(medida(4032, 3024)).toEqual([3000, 2250]);
    expect(medida(3024, 4032)).toEqual([2250, 3000]);
    expect(medida(1200, 800)).toEqual([1200, 800]);
  });
  it('PDF, equipamento e arquivo leve vão como vieram', async () => {
    const pesado = (b: BlobPart): File => new File([b, new Uint8Array(2_000_000)], 'x');
    for (const f of [pesado('%PDF-1.7'), pesado(jpg(jfif) as Uint8Array<ArrayBuffer>), new File([jpg(exif) as Uint8Array<ArrayBuffer>], 'leve.jpg')]) expect(await reduz(f)).toBe(f);
  });
});
