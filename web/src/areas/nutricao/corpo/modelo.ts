/** Busca o manequim uma vez só, e só quando alguém vai ver. */
import url from './medido.bin?url';
import { Corpo } from './forma';
import { abre } from './malha';

let vindo: Promise<Corpo> | null = null;
export const busca = (): Promise<Corpo> =>
  (vindo ??= fetch(url)
    .then((r) => (r.ok ? r.arrayBuffer() : Promise.reject(new Error('modelo'))))
    .then((b) => new Corpo(abre(b)))
    .catch((e: unknown) => {
      vindo = null;
      throw e;
    }));
