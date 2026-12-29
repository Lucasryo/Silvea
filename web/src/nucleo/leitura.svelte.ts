import { ErroApi } from './api';
import { espera } from './espera';

/** A rede caiu ou o servidor não deu conta: vale tentar de novo sozinho. Recusa, não. */
const passa = (e: unknown): boolean => !(e instanceof ErroApi) || e.status === 0 || e.status === 429 || e.status >= 500;

/**
 * Uma leitura que sabe dizer se já leu. Vazio só quer dizer "não tem" quando `estado` é `pronto`:
 * antes disso a tela diz que está lendo ou que não leu. Falhou, tenta de novo sozinha até conseguir.
 */
export class Leitura<T> {
  valor = $state.raw<T | undefined>(undefined);
  estado = $state<'lendo' | 'falhou' | 'pronto'>('lendo');
  readonly #busca: () => Promise<T>;
  #vez = 0;
  #falhas = 0;
  #relogio: ReturnType<typeof setTimeout> | undefined;

  constructor(busca: () => Promise<T>) {
    this.#busca = busca;
  }
  /** Lê agora. Nunca lança: quem chama olha o `estado`. A resposta de um pedido antigo não passa por cima da nova. */
  async le(): Promise<void> {
    if (this.estado === 'falhou') this.estado = 'lendo';
    await this.#vai();
  }
  async #vai(): Promise<void> {
    clearTimeout(this.#relogio);
    const vez = ++this.#vez;
    try {
      const v = await this.#busca();
      if (vez !== this.#vez) return;
      this.valor = v;
      this.estado = 'pronto';
      this.#falhas = 0;
    } catch (e) {
      if (vez !== this.#vez) return;
      this.estado = 'falhou';
      if (passa(e)) this.#relogio = setTimeout(() => void this.#vai(), espera(this.#falhas++, 4000, 60_000));
    }
  }
  /** A internet voltou: não espera o relógio. */
  acorda(): void {
    if (this.estado === 'falhou') void this.#vai();
  }
  larga(): void {
    this.#vez++;
    clearTimeout(this.#relogio);
  }
}
