import { lista } from '../nucleo/texto';
import type { Detalhe } from './tipos';

/** `Faces O e D, na 2ª visita`. A mesma frase que sai no papel, em `financeiro/src/papel.rs`: mudou uma, muda a outra. */
export function detalheFalado(descricao: string, d: Detalhe): string {
  if (!d || typeof d === 'string') return d?.trim() ?? '';
  const faces = d.faces ?? [], dente = `dente ${d.dente}`;
  const t = [
    d.dente && !descricao.includes(dente) ? dente : '',
    faces.length ? `${faces.length === 1 ? 'face' : 'faces'} ${lista(faces)}` : '',
    (d.visita ?? 1) > 1 ? `na ${d.visita}ª visita` : '',
  ].filter(Boolean).join(', ');
  return t && t[0]!.toUpperCase() + t.slice(1);
}
