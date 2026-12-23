import { le, recado } from '../nucleo/api';
import type { Id } from '../nucleo/tipos';
import { type Aparelho, type Aparelhos, type Hoje, ronda } from './dados';

/** O que toda parte da tela divide: o que falta e os aparelhos com o dia de cada um. */
export class Dados {
  hoje = $state.raw<Hoje | null>(null);
  aparelhos = $state.raw<Aparelhos | null>(null);
  erro = $state('');
  /** Conta cada busca: a parte aberta escuta e busca o que é só dela. */
  vez = $state(0);
  #vez = 0;
  async busca(): Promise<void> {
    const v = ++this.#vez;
    try {
      const [h, a] = await Promise.all([le<Hoje>('/vigilancia/hoje'), le<Aparelhos>('/aparelhos')]);
      if (v !== this.#vez) return;
      this.hoje = h;
      this.aparelhos = a;
      this.erro = '';
      this.vez = v;
    } catch (e) {
      if (v === this.#vez) this.erro = recado(e);
    }
  }
  troca(a: Aparelho): void {
    const l = this.aparelhos;
    if (l) this.aparelhos = { ...l, itens: l.itens.some((x) => x.id === a.id) ? l.itens.map((x) => (x.id === a.id ? a : x)) : [...l.itens, a] };
  }
  ronda(primeiro?: Id): Aparelho[] {
    return this.aparelhos ? ronda(this.aparelhos.itens, this.aparelhos.turno, primeiro) : [];
  }
}
