import { diz, ouve } from '../nucleo/noapp';

/** O mesmo jeito do ditado do navegador, com a voz do Android: dentro do aplicativo o navegador não sabe ouvir. */
export class FalaDoApp extends EventTarget {
  lang = 'pt-BR';
  continuous = true;
  interimResults = true;
  processLocally = false;
  onresult: ((e: { resultIndex: number; results: ArrayLike<{ isFinal: boolean; 0: { transcript: string } }> }) => void) | null = null;
  onerror: ((e: { error: string }) => void) | null = null;
  onend: (() => void) | null = null;
  #solta: (() => void) | null = null;

  /** O Android diz se já tem o português no aparelho. Sem resposta em um segundo, vale que não tem. */
  static available(): Promise<string> {
    return new Promise((ok) => {
      const solta = ouve('voz', (m) => fim(m.aqui === true));
      const fim = (aqui: boolean): void => {
        clearTimeout(t);
        solta();
        ok(aqui ? 'available' : 'unavailable');
      };
      const t = setTimeout(() => fim(false), 1000);
      diz({ t: 'temVoz' });
    });
  }
  static install(): Promise<boolean> {
    return Promise.resolve(false);
  }
  start(): void {
    this.#solta?.();
    this.#solta = ouve('fala', (m) => {
      if (m.q === 'erro') this.onerror?.({ error: String(m.texto) });
      else if (m.q === 'parou') {
        this.#solta?.();
        this.#solta = null;
        this.onend?.();
      } else this.onresult?.({ resultIndex: 0, results: [{ isFinal: m.q === 'fim', 0: { transcript: String(m.texto) } }] });
    });
    diz({ t: 'ouve', aqui: this.processLocally });
  }
  stop(): void {
    diz({ t: 'cala' });
  }
  abort(): void {
    this.#solta?.();
    this.#solta = null;
    diz({ t: 'cala' });
  }
}
