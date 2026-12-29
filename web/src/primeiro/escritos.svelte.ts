import { avisos } from '../nucleo/avisos.svelte';
import { leReais } from '../nucleo/dinheiro';
import type { Id } from '../nucleo/tipos';
import type { Tipo } from '../salas/catalogo';
import type { Catalogo } from '../salas/catalogo.svelte';
import { mudaPreco, SO_O_VALOR } from '../salas/guarda';

/** Os preços do primeiro dia: o que está escrito nos campos e ainda não foi guardado. */
export class Escritos {
  /** Sem nada aqui, o campo mostra o que a clínica tem. */
  campo = $state<Record<Id, string>>({});
  ruins = $state<Record<Id, string>>({});
  /** O atendimento que a pessoa está incluindo. */
  novo = $state({ nome: '', preco: '' });
  #fila: Promise<unknown> = Promise.resolve();
  constructor(readonly c: Pick<Catalogo, 'em' | 'muda'>) {}

  ficha(id: Id): Tipo | undefined {
    return this.c.em('tipos').find((t) => t.id === id);
  }
  /** Uma gravação por vez na lista toda: a seguinte parte da ficha já nova, e o silêncio de uma não cala o recado da outra. */
  naFila<T>(faz: () => Promise<T>): Promise<T> {
    const r = this.#fila.then(faz);
    this.#fila = r.catch(() => undefined);
    return r;
  }
  temNovo(): boolean {
    return Boolean(this.novo.nome.trim() || this.novo.preco.trim());
  }
  temPreco(): boolean {
    return this.temNovo() || this.c.em('tipos').some((t) => t.preco !== null || Boolean(this.campo[t.id]?.trim()));
  }
  /** Falso quando o que está escrito não se lê ou não foi guardado: continua no campo. */
  async poe(id: Id): Promise<boolean> {
    const x = this.campo[id]?.trim();
    if (x === undefined) return true;
    const valor = x ? leReais(x) : null;
    if (x && valor === null) {
      this.ruins[id] = SO_O_VALOR;
      return false;
    }
    return this.naFila(async () => {
      const t = this.ficha(id);
      if (t && t.preco !== valor) {
        // O primeiro preço já se vê no campo, e o recado cobriria o botão de seguir. Trocar ou apagar avisa, com Desfazer.
        const grava = (): Promise<boolean> => mudaPreco(this.c as Catalogo, t, valor);
        if (!(t.preco === null ? (await avisos.quieto(grava)).r : await grava())) return false;
      }
      if (this.campo[id]?.trim() === x) delete this.campo[id];
      return true;
    });
  }
  tira(id: Id): Promise<void> {
    return this.naFila(async () => {
      const t = this.ficha(id);
      if (t && (await this.c.muda('tipos', t, { ativo: false }, `${t.nome} saiu da lista.`))) delete this.campo[id];
    });
  }
}
