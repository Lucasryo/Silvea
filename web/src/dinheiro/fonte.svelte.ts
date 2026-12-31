import { le, recado } from '../nucleo/api';
import type { Mudou } from '../nucleo/aovivo';
import { aoVivo } from '../nucleo/sessao.svelte';

/** O que a tela mostra. Enquanto busca de novo, o que já estava continua no lugar, e só a última busca vale. */
export class Fonte<T> {
  dado = $state.raw<T | null>(null);
  erro = $state('');
  indo = $state(false);
  #vez = 0;
  readonly #busca: () => Promise<T>;
  constructor(busca: () => Promise<T>) {
    this.#busca = busca;
  }
  readonly busca = async (): Promise<void> => {
    const v = ++this.#vez;
    this.indo = true;
    try {
      const d = await this.#busca();
      if (v !== this.#vez) return;
      this.dado = d;
      this.erro = '';
    } catch (e) {
      if (v === this.#vez) this.erro = recado(e);
    } finally {
      if (v === this.#vez) this.indo = false;
    }
  };
}

interface Pagina<T> { itens: T[]; cursor?: string | null }
/** Segue o `cursor` até ele ser `null`: a página pode vir com menos linhas do que cabe. A primeira traz o resto da resposta. */
export async function tudo<T, P extends Pagina<T> = Pagina<T>>(caminho: string, sinal?: AbortSignal): Promise<{ itens: T[]; primeira: P }> {
  const cola = caminho.includes('?') ? '&' : '?';
  const primeira = await le<P>(caminho, { sinal });
  const itens = [...primeira.itens];
  for (let c = primeira.cursor, antes = ''; c && c !== antes; ) {
    antes = c;
    const p = await le<Pagina<T>>(`${caminho}${cola}cursor=${encodeURIComponent(c)}`, { sinal });
    itens.push(...p.itens);
    c = p.cursor;
  }
  return { itens, primeira };
}

/**
 * Quanto espera a leitura de garantia. Quem deixa passar um aviso porque ele não muda a lista ainda relê uma vez, sem
 * pressa: o que mudou sem aviso próprio, como o preço ou o convênio da ficha, não fica velho na tela o dia inteiro.
 */
export const garantia = (): number => 300_000 + Math.random() * 30_000;

/** Busca de novo quando algo destes tipos muda. Junta avisos seguidos, diz quais foram, e sorteia a espera: a equipe toda ouve junto. */
export function vigia(tipos: string[], faz: (quais: string[]) => void): () => void {
  let t: ReturnType<typeof setTimeout> | undefined;
  const quais = new Set<string>();
  const logo = (tipo: string): void => {
    quais.add(tipo);
    clearTimeout(t);
    t = setTimeout(() => {
      const v = [...quais];
      quais.clear();
      faz(v);
    }, 200 + Math.random() * 500);
  };
  const para = [aoVivo.ouve('mudou', (d) => void (tipos.includes((d as Mudou).tipo) && logo((d as Mudou).tipo))), aoVivo.ouve('recarregue', () => logo('recarregue'))];
  // O horário vem num aviso só dele, com o horário dentro, e não em `mudou`.
  if (tipos.includes('compromisso')) para.push(aoVivo.ouve('compromisso', () => logo('compromisso')));
  return () => {
    clearTimeout(t);
    para.forEach((f) => f());
  };
}
