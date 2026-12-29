import { passos } from '../desfazer/passos.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import type { Id, Paciente } from '../nucleo/tipos';

/** A ficha que esta pessoa acabou de criar, para o Marcar sugerir. Vive só na memória da página, por pouco tempo, e some quando ela é marcada ou quando um passo se desfaz. */
export const VALE_MS = 15 * 60_000;
let ultima = $state.raw<{ id: Id; nome: string; de: Id | undefined; quando: number } | null>(null);
let solta: (() => void) | undefined;

export const recente = {
  poe(p: Pick<Paciente, 'id' | 'nome'> & { nome_social?: string | null | undefined }): void {
    ultima = { id: p.id, nome: p.nome_social ?? p.nome, de: sessao.eu?.usuario.id, quando: Date.now() };
    solta ??= passos.aoVoltar(() => (ultima = null));
  },
  get quem(): { id: Id; nome: string } | null {
    return ultima && ultima.de === sessao.eu?.usuario.id && Date.now() - ultima.quando < VALE_MS ? { id: ultima.id, nome: ultima.nome } : null;
  },
  esquece(id: Id): void {
    if (ultima?.id === id) ultima = null;
  },
};
