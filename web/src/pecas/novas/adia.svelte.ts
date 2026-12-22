import { onDestroy } from 'svelte';

const PRAZO = 8000;
/**
 * Segura uma escrita por oito segundos, para dar para voltar atrás no que o servidor não desfaz.
 * A tela já mostra como vai ficar. Sair da tela ou fechar a aba não perde nada: manda na hora.
 */
export class Adia<T> {
  itens = $state.raw<T[]>([]);
  resta = $state(PRAZO);
  parada = $state(false);
  mandando = $state(false);
  readonly de = PRAZO;
  #t: ReturnType<typeof setInterval> | undefined;
  #indo: T[] | undefined;
  readonly #manda: (x: T, saindo: boolean) => Promise<unknown>;
  readonly #fim: (falharam: T[], erro: unknown) => Promise<void> | void;
  constructor(manda: (x: T, saindo: boolean) => Promise<unknown>, fim: (falharam: T[], erro: unknown) => Promise<void> | void) {
    this.#manda = manda;
    this.#fim = fim;
    const some = (): void => void this.ja(true);
    addEventListener('pagehide', some);
    onDestroy(() => {
      removeEventListener('pagehide', some);
      some();
    });
  }
  /** Um conjunto novo não apaga o anterior: o que esperava vai na frente. */
  poe(itens: T[]): void {
    void this.ja();
    this.itens = itens;
    this.resta = PRAZO;
    this.parada = false;
    this.#t = setInterval(() => {
      if (this.parada) return;
      this.resta -= 250;
      if (this.resta <= 0) void this.ja();
    }, 250);
  }
  readonly segura = (): void => void (this.parada = true);
  readonly segue = (): void => void (this.parada = false);
  desfaz(): void {
    clearInterval(this.#t);
    this.itens = [];
  }
  async ja(saindo = false): Promise<void> {
    // Com outro conjunto a caminho, este espera a vez. Saindo da página não há vez para esperar.
    if (!this.itens.length || this.itens === this.#indo || (this.mandando && !saindo)) return;
    clearInterval(this.#t);
    this.mandando = true;
    const vez = (this.#indo = this.itens);
    const falharam: T[] = [];
    let erro: unknown;
    const fila = [...vez];
    // Quatro por vez: um lote grande não pode ocupar sozinho as conexões da clínica.
    const um = async (): Promise<void> => {
      for (let x = fila.shift(); x !== undefined; x = fila.shift()) {
        const y = x;
        await this.#manda(y, saindo).catch((e: unknown) => {
          erro = e;
          falharam.push(y);
        });
      }
    };
    await Promise.all(Array.from({ length: saindo ? vez.length : 4 }, um));
    await this.#fim(falharam, erro);
    if (this.itens === vez) this.itens = [];
    this.mandando = false;
  }
}
