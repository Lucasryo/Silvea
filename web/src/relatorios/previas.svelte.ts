import { SvelteMap } from 'svelte/reactivity';
import { busca } from '../nucleo/api';
import { pegaRelatorio } from './fechado';
import { antesDe, perfil, vitrine, type Vitrine } from './leitura';
import type { Periodo } from './tipos';

export interface Previa { v: Vitrine; perfil: number[]; antes?: Vitrine | undefined }
const VALE = 120_000;
const JUNTOS = 3;
const DINHEIRO = ['caixa', 'producao', 'orcamento'];
/** Os avisos que mudam cada relatório. O que não está aqui, como o da equipe, muda com qualquer um. */
export const MUDA_COM: Record<string, string[]> = {
  atendimentos: [], tipos: [], faltas: [], cancelamentos: [], espera: [], novos: [], sumidos: [],
  recebido: DINHEIRO, movimento: DINHEIRO, saidas: DINHEIRO, a_receber: DINHEIRO, devolucoes: DINHEIRO, estornos: DINHEIRO,
  producao: DINHEIRO, margem: DINHEIRO, convenios: DINHEIRO, orcamentos: DINHEIRO, receita_saude: DINHEIRO,
  opiniao: ['opiniao'], estoque: ['estoque'],
};
export const AVISOS = [...DINHEIRO, 'opiniao', 'estoque'];

interface Pedido { id: string; p: Periodo; k: string; /** O número de agora que este compara. */ de?: string }
/**
 * O número de cada relatório do catálogo. Três pedidos por vez, os de agora antes dos de comparação,
 * e o que já veio há pouco não se pede de novo.
 */
class Previas {
  #tem = new SvelteMap<string, Previa & { linhas: number }>();
  /** Quando saiu o pedido do que está guardado. O que mudou depois disso não está nele. */
  #quando = new Map<string, number>();
  #indo = new Map<string, { x: Pedido; desde: number; corta: AbortController }>();
  #fila: Pedido[] = [];
  #avisos = new Map<string, number>();
  /** O que veio antes disto está velho, seja qual for o relatório. */
  #tudo = 0;
  #resto: ReturnType<typeof setTimeout> | undefined;
  readonly #k = (id: string, p: Periodo): string => `${id}|${p.de}|${p.ate}`;
  de(id: string, p: Periodo): Previa | undefined {
    const agora = this.#tem.get(this.#k(id, p));
    const antes = this.#tem.get(this.#k(id, antesDe(p)));
    return agora && { ...agora, antes: antes?.linhas ? antes.v : undefined };
  }
  para(): void {
    this.#fila = [];
    for (const k of this.#indo.keys()) this.#corta(k);
    if (this.#resto) this.#vence();
  }
  /**
   * Algo mudou na clínica. O número que o aviso muda se refaz na próxima busca. A comparação e o que muda sem avisar
   * esperam até dois minutos: numa manhã cheia, dez avisos viram uma volta só. `denovo` busca quando a espera acaba.
   */
  avisa(tipos: string[], denovo: () => void): void {
    const agora = Date.now();
    for (const t of tipos) this.#avisos.set(t, agora);
    // O fio caiu e voltou: não se sabe o que se perdeu.
    if (tipos.includes('recarregue')) return this.#vence();
    this.#resto ??= setTimeout(() => {
      this.#vence();
      denovo();
    }, VALE);
  }
  #vence(): void {
    clearTimeout(this.#resto);
    this.#resto = undefined;
    this.#tudo = Math.max(...this.#avisos.values());
  }
  #velho(x: Pedido, desde: number): boolean {
    const mudou = x.de ? [] : [...this.#avisos].filter(([t]) => MUDA_COM[x.id]?.includes(t) ?? true).map(([, q]) => q);
    return Date.now() - desde >= VALE || desde < Math.max(this.#tudo, ...mudou);
  }
  #corta(k: string): void {
    this.#indo.get(k)?.corta.abort();
    this.#indo.delete(k);
  }
  /** Só o que está em `ids`. O resto da fila sai dela, e o que já está no caminho chega. `outro` é o período de quem não segue o do catálogo. */
  busca(ids: string[], geral: Periodo, outro: Record<string, Periodo> = {}): void {
    const agora = (id: string): Pedido => ({ id, p: outro[id] ?? geral, k: this.#k(id, outro[id] ?? geral) });
    const antes = (id: string): Pedido => ({ id, p: antesDe(agora(id).p), k: this.#k(id, antesDe(agora(id).p)), de: agora(id).k });
    for (const [k, { x, desde }] of this.#indo) {
      const y = [agora(x.id), antes(x.id)].find((q) => q.k === k);
      if (!y || this.#velho(y, desde)) this.#corta(k);
    }
    this.#fila = [...ids.map(agora), ...ids.map(antes)].filter((x) => !this.#indo.has(x.k) && this.#velho(x, this.#quando.get(x.k) ?? 0));
    this.#anda();
  }
  #anda(): void {
    while (this.#indo.size < JUNTOS && this.#fila.length) void this.#pega(this.#fila.shift()!);
  }
  async #pega(x: Pedido): Promise<void> {
    // Sem o número de agora, nem a caminho, não há o que comparar.
    if (x.de && !this.#quando.has(x.de) && !this.#indo.has(x.de)) return;
    const meu = { x, desde: Date.now(), corta: new AbortController() };
    this.#indo.set(x.k, meu);
    const r = await pegaRelatorio(x.id, `/relatorios/${x.id}${busca({ ...x.p })}`, meu.corta.signal).catch(() => null);
    // Cortado: outro já está no lugar, e a resposta atrasada não passa por cima.
    if (this.#indo.get(x.k) !== meu) return;
    this.#indo.delete(x.k);
    if (r) {
      const v = vitrine(x.id, r);
      this.#tem.set(x.k, { v, perfil: perfil(r, v.i, x.p), linhas: r.linhas.length });
      this.#quando.set(x.k, meu.desde);
    }
    this.#anda();
  }
}
export const previas = new Previas();
