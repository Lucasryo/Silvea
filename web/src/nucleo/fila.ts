/** Salva sozinho: espera parar de digitar, um pedido por vez, e guarda cópia até o servidor confirmar. */
import { espera } from './espera';

export type EstadoFila = 'salvo' | 'salvando' | 'sem_conexao' | 'conflito' | 'recusado';
export interface Guarda<T> {
  le(): T | null;
  poe(v: T): void;
  tira(): void;
}
export interface Meios<T> {
  /** Manda e devolve a nova versão. */
  manda: (dado: T, versao: number) => Promise<{ versao: number }>;
  /** Diz o que fazer com o erro. `repete` tenta de novo sozinho. */
  entende: (e: unknown) => 'repete' | 'conflito' | 'recusado';
  muda: (estado: EstadoFila, erro?: unknown) => void;
  guarda?: Guarda<T>;
  sorte?: () => number;
}
export const CALMA = 800;
/** As que ainda podem ter texto por subir: sair do sistema espera por elas. */
const VIVAS = new Set<{ esvazia: () => Promise<boolean> }>();
/** Sobe o que falta de todas. Falso se algo ficou, ou se a internet não respondeu a tempo. */
export function esvaziaTodas(teto = 4000): Promise<boolean> {
  if (!VIVAS.size) return Promise.resolve(true);
  let t: ReturnType<typeof setTimeout>;
  const tarde = new Promise<boolean>((ok) => (t = setTimeout(() => ok(false), teto)));
  return Promise.race([Promise.all([...VIVAS].map((f) => f.esvazia())).then((l) => l.every(Boolean)), tarde]).finally(() => clearTimeout(t));
}

export class Fila<T> {
  #m: Meios<T>;
  #versao: number;
  #novo: { dado: T } | null = null;
  #indo: Promise<void> | null = null;
  #t: ReturnType<typeof setTimeout> | undefined;
  #falhas = 0;
  #parada = false;
  #fim = false;
  estado: EstadoFila = 'salvo';

  constructor(versao: number, meios: Meios<T>) {
    this.#versao = versao;
    this.#m = meios;
    VIVAS.add(this);
  }
  get versao(): number {
    return this.#versao;
  }
  /** Ainda tem coisa que o servidor não confirmou? */
  get pendente(): boolean {
    return this.#novo !== null || this.#indo !== null;
  }
  #vira(e: EstadoFila, erro?: unknown): void {
    this.estado = e;
    if (!this.#fim) this.#m.muda(e, erro);
  }
  poe(dado: T): void {
    if (this.#fim) return;
    this.#novo = { dado };
    this.#m.guarda?.poe(dado);
    if (this.#parada) return;
    if (this.estado === 'salvo' || this.estado === 'recusado') this.#vira('salvando');
    // Sem rede, quem manda é a espera sorteada: digitar não acelera a repetição.
    if (this.#falhas === 0) this.#marca(CALMA);
  }
  #marca(ms: number): void {
    clearTimeout(this.#t);
    this.#t = setTimeout(() => void this.#vai(), ms);
  }
  async #vai(): Promise<void> {
    clearTimeout(this.#t);
    if (this.#indo) return this.#indo;
    if (!this.#novo || this.#parada) return;
    const leva = this.#novo;
    this.#novo = null;
    this.#indo = (async () => {
      try {
        const r = await this.#m.manda(leva.dado, this.#versao);
        this.#versao = r.versao;
        this.#falhas = 0;
        if (!this.#novo) {
          this.#m.guarda?.tira();
          this.#vira('salvo');
        } else {
          this.#vira('salvando');
          this.#marca(CALMA);
        }
      } catch (e) {
        // O que chegou depois ganha do que falhou.
        this.#novo ??= leva;
        const q = this.#m.entende(e);
        if (q === 'repete') {
          this.#vira('sem_conexao', e);
          this.#marca(espera(this.#falhas++, 1500, 20_000, this.#m.sorte));
        } else {
          this.#parada = q === 'conflito';
          this.#vira(q, e);
        }
      } finally {
        this.#indo = null;
      }
    })();
    return this.#indo;
  }
  /** A rede voltou: tenta já. */
  acorda(): void {
    if (this.#novo && !this.#parada && this.#falhas) this.#marca(espera(0, 300, 1000, this.#m.sorte));
  }
  /** Manda tudo e espera. Verdadeiro se não sobrou nada. */
  async esvazia(): Promise<boolean> {
    for (let i = 0; i < 4 && this.pendente && !this.#parada; i++) {
      await (this.#indo ?? this.#vai());
      if (this.estado === 'sem_conexao' || this.estado === 'recusado') break;
    }
    return !this.pendente;
  }
  /** A pessoa escolheu o que vale depois de um conflito. */
  resolve(versao: number, dado: T | null): void {
    this.#versao = versao;
    this.#parada = false;
    this.#falhas = 0;
    this.#novo = null;
    if (dado === null) {
      this.#m.guarda?.tira();
      this.#vira('salvo');
    } else {
      this.poe(dado);
      this.#vira('salvando');
    }
  }
  /** O último dado que ainda não subiu, para mandar ao fechar a aba. */
  resto(): T | null {
    return this.#parada ? null : (this.#novo?.dado ?? null);
  }
  encerra(): void {
    this.#fim = true;
    VIVAS.delete(this);
    clearTimeout(this.#t);
  }
}
