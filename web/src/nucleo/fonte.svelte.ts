import { le, recado } from './api';

/** Uma leitura do servidor: o que veio, o que falhou, e olhar de novo. Falhou depois de ter vindo, fica o de antes na tela. */
export class Fonte<T> {
  v = $state.raw<T | null>(null);
  erro = $state('');
  #rota: () => string;
  #n = 0;
  constructor(rota: () => string) {
    this.#rota = rota;
  }
  olha = async (): Promise<void> => {
    const n = ++this.#n;
    try {
      const v = await le<T>(this.#rota());
      if (n !== this.#n) return;
      this.v = v;
      this.erro = '';
    } catch (e) {
      if (n === this.#n) this.erro = recado(e);
    }
  };
}
