/**
 * Foto tirada pelo celular sai do aparelho menor: 12 megapixels para ler um papel é internet e disco à toa. Só a foto de câmera
 * muda. PDF, DICOM, PNG e o JPG que o equipamento do laboratório exportou vão inteiros, porque neles cada ponto pode contar.
 */
/** Uma folha A4 inteira com este lado dá perto de 260 pontos por polegada: mais que o papel que a clínica imprime e relê. */
export const LADO = 3000;
/** Abaixo disto não vale mexer. */
export const LEVE = 1_200_000;
const QUALIDADE = 0.86;

/** JPG que traz a ficha da câmera, no começo do arquivo. Quem exporta de equipamento ou de conversa não a escreve. */
export function daCamera(b: Uint8Array): boolean {
  if (b[0] !== 0xff || b[1] !== 0xd8) return false;
  for (let i = 2; i + 10 < b.length && b[i] === 0xff; ) {
    const marca = b[i + 1]!;
    if (marca === 0xe1 && String.fromCharCode(...b.slice(i + 4, i + 8)) === 'Exif') return true;
    if (marca === 0xda) return false;
    i += 2 + ((b[i + 2]! << 8) | b[i + 3]!);
  }
  return false;
}
/** O tamanho novo, sem esticar nem entortar. */
export function medida(l: number, a: number, lado = LADO): [number, number] {
  const k = Math.min(1, lado / Math.max(l, a));
  return [Math.round(l * k), Math.round(a * k)];
}

/** Devolve a foto menor, ou o mesmo arquivo quando não é foto de câmera, quando já é leve ou quando o aparelho não consegue. */
export async function reduz(f: File): Promise<File> {
  if (f.size <= LEVE) return f;
  try {
    if (!daCamera(new Uint8Array(await f.slice(0, 262_144).arrayBuffer()))) return f;
    const i = await createImageBitmap(f);
    const [l, a] = medida(i.width, i.height);
    const c = document.createElement('canvas');
    c.width = l;
    c.height = a;
    const t = c.getContext('2d')!;
    t.imageSmoothingQuality = 'high';
    t.drawImage(i, 0, 0, l, a);
    i.close();
    const b = await new Promise<Blob | null>((ok) => c.toBlob(ok, 'image/jpeg', QUALIDADE));
    c.width = c.height = 0;
    return b && b.size < f.size * 0.9 ? new File([b], f.name, { type: 'image/jpeg', lastModified: f.lastModified }) : f;
  } catch {
    return f;
  }
}
