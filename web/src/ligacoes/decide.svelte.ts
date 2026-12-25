import { vigia } from '../dinheiro/fonte.svelte';
import { le } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import type { Lista } from '../nucleo/tipos';

/** Quem responde aos pedidos de uma IA é quem poderia fazer o que ela pede. O servidor mostra a cada um só os seus. */
export const decideIa = (): boolean => sessao.tem('ia_ligada') && (['EditarAgenda', 'EditarPaciente', 'GerenciarCampanhas'] as const).some((p) => sessao.pode(p));

/** Quantos esperam, para o sino e para a aba de Recados. */
class PedemIa {
  n = $state(0);
  #vez = 0;
  liga(): () => void {
    const olha = (): void => {
      const v = ++this.#vez;
      void le<Lista<unknown>>('/ligacoes/ia/pedidos').then((r) => { if (v === this.#vez) this.n = r.itens.length; }, () => {});
    };
    olha();
    const para = vigia(['pedido_ia'], olha);
    // O pedido vence sem ninguém avisar.
    const t = setInterval(() => void (document.hidden || olha()), 300_000);
    return () => {
      this.#vez++;
      this.n = 0;
      clearInterval(t);
      para();
    };
  }
}
export const pedemIa = new PedemIa();
