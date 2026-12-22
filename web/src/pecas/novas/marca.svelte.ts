import { SvelteSet } from 'svelte/reactivity';

/** As linhas marcadas de uma lista. Com Shift, marca o trecho inteiro desde a última. */
export class Marca {
  readonly ids = new SvelteSet<string>();
  #ultima = '';
  toca(id: string, ordem: string[], trecho = false): void {
    const sim = !this.ids.has(id);
    const [a, b] = [ordem.indexOf(this.#ultima), ordem.indexOf(id)];
    const alvo = trecho && a >= 0 && b >= 0 ? ordem.slice(Math.min(a, b), Math.max(a, b) + 1) : [id];
    for (const x of alvo) sim ? this.ids.add(x) : this.ids.delete(x);
    this.#ultima = id;
  }
  tudo(ordem: string[]): void {
    const cheia = ordem.every((x) => this.ids.has(x));
    for (const x of ordem) cheia ? this.ids.delete(x) : this.ids.add(x);
  }
  limpa(): void {
    this.ids.clear();
    this.#ultima = '';
  }
}
