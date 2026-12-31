/** Cópia do que ainda não subiu. Vive só nesta aba, some quando o servidor confirma e ao sair do sistema. */
import { naAba } from './caixa';
import { RASCUNHO, sessao } from './sessao.svelte';
import type { Guarda } from './fila';
import type { Id } from './tipos';

export { igual } from './igual';

interface Cofre<T> { v: T; versao: number; de: Id | undefined }
export interface Copia<T> extends Guarda<T> {
  /** O que ficou de antes, se for desta mesma pessoa. */
  antiga: () => { v: T; versao: number } | null;
  /** A cópia passa a valer sobre esta versão. */
  remarca: (versao: number) => void;
}
export function copia<T>(id: Id, versao: () => number): Copia<T> {
  const chave = RASCUNHO + id;
  const abre = (): Cofre<T> | null => {
    try {
      const c = JSON.parse(sessionStorage.getItem(chave) ?? 'null') as Cofre<T> | null;
      return c && c.de === sessao.eu?.usuario.id ? c : null;
    } catch {
      return null;
    }
  };
  const poe = (v: T, n: number): void => {
    try {
      sessionStorage.setItem(chave, JSON.stringify({ v, versao: n, de: sessao.eu?.usuario.id } satisfies Cofre<T>));
    } catch {
      /* sem espaço: a memória da página ainda tem o texto */
    }
  };
  return {
    le: () => abre()?.v ?? null,
    poe: (v) => poe(v, versao()),
    tira: () => naAba.tira(chave),
    antiga: abre,
    remarca: (n) => {
      const c = abre();
      if (c) poe(c.v, n);
    },
  };
}
