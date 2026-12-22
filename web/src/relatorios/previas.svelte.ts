import { SvelteMap } from 'svelte/reactivity';
import { busca } from '../nucleo/api';
import { pegaRelatorio } from './fechado';
import { antesDe, perfil, vitrine, type Vitrine } from './leitura';
import type { Periodo, Relatorio } from './tipos';

export interface Previa { v: Vitrine; perfil: number[]; antes?: Vitrine | undefined }
const VALE = 120_000;
/**
 * O número de cada relatório do catálogo. Três pedidos por vez, os de agora antes dos de comparação,
 * e o que já veio há pouco não se pede de novo.
 */
class Previas {
  #tem = new SvelteMap<string, Previa>();
  #quando = new Map<string, number>();
  #corta: AbortController | undefined;
  readonly #k = (id: string, p: Periodo): string => `${id}|${p.de}|${p.ate}`;
  de(id: string, p: Periodo): Previa | undefined {
    return this.#tem.get(this.#k(id, p));
  }
  para(): void {
    this.#corta?.abort();
  }
  limpa(): void {
    this.#quando.clear();
  }
  /** `outro` é o período de quem não segue o do catálogo. */
  async busca(ids: string[], geral: Periodo, outro: Record<string, Periodo> = {}): Promise<void> {
    const de = (id: string): Periodo => outro[id] ?? geral;
    this.para();
    const corta = (this.#corta = new AbortController());
    const pega = async (id: string, q: Periodo): Promise<Relatorio | null> => pegaRelatorio(id, `/relatorios/${id}${busca({ ...q })}`, corta.signal).catch(() => null);
    const velho = ids.filter((id) => Date.now() - (this.#quando.get(this.#k(id, de(id))) ?? 0) > VALE);
    const comparar: string[] = [];
    const roda = async (fila: string[], faz: (id: string) => Promise<void>): Promise<void> => {
      const v = [...fila];
      const um = async (): Promise<void> => {
        for (let id = v.shift(); id && !corta.signal.aborted; id = v.shift()) await faz(id);
      };
      await Promise.all([um(), um(), um()]);
    };
    await roda(velho, async (id) => {
      const p = de(id);
      const r = await pega(id, p);
      if (!r || corta.signal.aborted) return;
      const v = vitrine(id, r);
      this.#tem.set(this.#k(id, p), { v, perfil: perfil(r, v.i, p), antes: this.de(id, p)?.antes });
      comparar.push(id);
    });
    await roda(comparar, async (id) => {
      const r = await pega(id, antesDe(de(id)));
      const k = this.#k(id, de(id));
      const agora = this.#tem.get(k);
      if (!r || !agora || corta.signal.aborted) return;
      this.#tem.set(k, { ...agora, antes: r.linhas.length ? vitrine(id, r) : undefined });
      this.#quando.set(k, Date.now());
    });
  }
}
export const previas = new Previas();
