/** Busca cada parte do modelo uma vez só, e só quando alguém precisa dela. */
import ossos from './modelo/ossos.bin?url';
import orgaos from './modelo/orgaos.bin?url';
import pele from './modelo/pele.bin?url';
import vasos from './modelo/vasos.bin?url';
import { abreModelo, type Malha } from './malha';

const ONDE = { pele, orgaos, ossos, vasos };
export type Parte = keyof typeof ONDE;
const vindo = new Map<Parte, Promise<Map<string, Malha>>>();

export async function baixa(url: string): Promise<Map<string, Malha>> {
  const r = await fetch(url);
  if (!r.ok) throw new Error('modelo');
  return abreModelo(await r.arrayBuffer());
}
export function busca(p: Parte): Promise<Map<string, Malha>> {
  let v = vindo.get(p);
  if (!v) {
    v = baixa(ONDE[p]);
    // Falhou por rede: a próxima vez tenta de novo.
    v.catch(() => vindo.delete(p));
    vindo.set(p, v);
  }
  return v;
}
