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
  confirma = $state.raw<{ faz: (o: PinEMotivo) => Promise<void>; desiste: () => void } | null>(null);
  pede(de: Origem | null = null, depois?: () => void): void {
    this.quer ??= { de, depois };
  }
  /** Repete o pedido com o PIN e o motivo. Quem chamou espera como se fosse um pedido só; desistindo, recebe o recado de antes. */
  comPin<T>(e: unknown, de_novo: (o: PinEMotivo) => Promise<T>): Promise<T> {
    return new Promise((certo, errado) => {
      this.confirma = {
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
