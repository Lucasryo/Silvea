import { ErroApi, pede } from '../../nucleo/api';
import { espera } from '../../nucleo/espera';
import { copia } from '../../nucleo/guarda';
import { uuid7 } from '../../nucleo/id';
import { sessao } from '../../nucleo/sessao.svelte';
import { horaDe } from '../../nucleo/tempo';
import type { Id } from '../../nucleo/tipos';
import type { Ponto } from './regra';

export type Anotado = Omit<Ponto, 'id' | 'quando' | 'por' | 'pode_tirar' | 'preso'> & { /** A pessoa olhou de novo o número estranho. */ conferido?: boolean };
interface Preso { id: Id; p: Anotado; /** O instante na tela, para desenhar. */ em: number; /** Dois relógios: o que só anda para a frente, e o da parede, para quem recarregou a página. */ corre: number; origem: number; parede: number }
export const MAXIMO = 7200;

/**
 * Há quantos segundos foi. O relógio que ninguém acerta para enquanto o tablet dorme, e o da parede pode ser atrasado à
 * mão: na mesma página vale o que andou mais. Depois de recarregar só resta o da parede.
 */
export function haQuanto(x: Pick<Preso, 'corre' | 'origem' | 'parede'>, corre = performance.now(), origem = performance.timeOrigin, parede = Date.now()): number {
  return Math.max(0, Math.round(Math.max(parede - x.parede, x.origem === origem ? corre - x.corre : 0) / 1000));
}

/**
 * O que se anota na sala entra na tela na hora e sobe sozinho, um de cada vez e na ordem. Sem internet fica guardado
 * nesta aba e vai quando ela volta, com o mesmo id e com há quanto tempo foi medido.
 */
export class Caderno {
  presos = $state.raw<Preso[]>([]);
  /** Verdadeiro quando a última tentativa não chegou ao servidor. */
  semRede = $state(false);
  /** O que o servidor não aceitou. Fica à vista até a pessoa ver: anotação não some calada. */
  recusados = $state.raw<{ p: Ponto; motivo: string }[]>([]);
  #id: Id;
  #entrou: (p: Ponto) => void;
  #guarda;
  #t: ReturnType<typeof setTimeout> | undefined;
  #indo = false;
  #falhas = 0;
  #fim = false;
  constructor(cirurgia: Id, entrou: (p: Ponto) => void) {
    this.#id = cirurgia;
    this.#entrou = entrou;
    this.#guarda = copia<Preso[]>(`cirurgia.${cirurgia}`, () => 0);
    this.presos = this.#guarda.le() ?? [];
    addEventListener('online', this.acorda);
    if (this.presos.length) void this.#vai();
  }
  readonly pontos = $derived<Ponto[]>(this.presos.map((x) => ({ ...x.p, id: x.id, quando: new Date(x.em).toISOString(), preso: true })));
  #poe(l: Preso[]): void {
    this.presos = l;
    if (l.length) this.#guarda.poe(l);
    else this.#guarda.tira();
  }
  anota(p: Anotado, agora: number): void {
    this.#poe([...this.presos, { id: uuid7(), p, em: agora, corre: performance.now(), origem: performance.timeOrigin, parede: Date.now() }]);
    void this.#vai();
  }
  /** Ainda não subiu: sai daqui sem perguntar a ninguém. O que está a caminho espera a resposta. */
  tira(id: Id): boolean {
    if (this.#indo && this.presos[0]?.id === id) return false;
    this.#poe(this.presos.filter((x) => x.id !== id));
    return true;
  }
  viu(id: Id): void {
    this.recusados = this.recusados.filter((x) => x.p.id !== id);
  }
  readonly acorda = (): void => {
    this.#falhas = 0;
    void this.#vai();
  };
  async #vai(): Promise<void> {
    clearTimeout(this.#t);
    if (this.#indo || this.#fim) return;
    this.#indo = true;
    while (this.presos.length && !this.#fim) {
      const x = this.presos[0]!;
      const ha = haQuanto(x);
      const p: Ponto = { ...x.p, id: x.id, quando: new Date(x.em).toISOString() };
      const nota = ha > MAXIMO ? [x.p.nota, `Anotado às ${horaDe(x.em, sessao.fuso)}, sem internet`].filter(Boolean).join('. ') : x.p.nota;
      try {
        const r = await pede<{ ponto: Ponto }>('POST', `/cirurgias/${this.#id}/linha`, { id: x.id, ...x.p, nota: nota ?? null, ...(ha > 2 && { ha_s: Math.min(MAXIMO, ha) }) }, { repete: true, tentativas: 1 });
        this.#entrou(r.ponto);
      } catch (e) {
        if (!(e instanceof ErroApi) || !e.status || e.status === 401 || e.status >= 500) {
          this.semRede = true;
          this.#indo = false;
          if (!this.#fim) this.#t = setTimeout(() => void this.#vai(), espera(this.#falhas++, 1500, 20_000));
          return;
        }
        this.recusados = [...this.recusados, { p, motivo: e.message }];
      }
      this.semRede = false;
      this.#falhas = 0;
      this.#poe(this.presos.filter((y) => y.id !== x.id));
    }
    this.#indo = false;
  }
  encerra(): void {
    this.#fim = true;
    clearTimeout(this.#t);
    removeEventListener('online', this.acorda);
  }
}
