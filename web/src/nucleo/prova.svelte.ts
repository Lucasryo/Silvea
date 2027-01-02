import type { Origem } from '../pecas/lugar';

interface PinEMotivo { pin: string; motivo: string }
/**
 * Duas perguntas que o servidor faz no meio de um pedido, e que qualquer tela pode receber. A janela de cada uma é uma só, em
 * `acesso/DaConta.svelte`.
 */
class Prova {
  /** É você mesmo? Quando a senha foi dada por outra pessoa, ou o PIN se perdeu. */
  quer = $state.raw<{ de: Origem | null; /** O que fazer com a prova na mão. */ depois?: (() => void) | undefined } | null>(null);
  /** Dar registro a alguém, ou se pôr como quem atende, pede PIN e motivo. */
  confirma = $state.raw<{ /** O que a tela já sabe do motivo. */ porque: string; faz: (o: PinEMotivo) => Promise<void>; desiste: () => void } | null>(null);
  /** Quem parou no meio de um pedido e segue assim que a pessoa provar. */
  #esperam: ((provou: boolean) => void)[] = [];
  #dispensou = false;
  pede(de: Origem | null = null, depois?: () => void): void {
    this.quer ??= { de, depois };
  }
  /** O prontuário pediu a prova: abre a janela uma vez, e o pedido continua de onde parou. Quem fechou a janela não a vê de novo a cada tela que só lê. */
  aguarda(so_le: boolean): Promise<boolean> {
    if (so_le && this.#dispensou && !this.quer) return Promise.resolve(false);
    this.pede();
    return new Promise((r) => this.#esperam.push(r));
  }
  /** A janela fechou, com a prova ou sem ela. */
  fim(provou: boolean): void {
    this.#dispensou = !provou;
    for (const r of this.#esperam.splice(0)) r(provou);
  }
  /** Repete o pedido com o PIN e o motivo. Quem chamou espera como se fosse um pedido só; desistindo, recebe o recado de antes. */
  comPin<T>(e: unknown, de_novo: (o: PinEMotivo) => Promise<T>, porque = ''): Promise<T> {
    return new Promise((certo, errado) => {
      this.confirma = {
        porque,
        faz: async (o) => certo(await de_novo(o)),
        desiste: () => {
          this.confirma = null;
          errado(e as Error);
        },
      };
    });
  }
}
export const prova = new Prova();
