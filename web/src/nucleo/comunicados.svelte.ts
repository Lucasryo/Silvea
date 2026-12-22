import { le } from './api';
import { aoVivo } from './sessao.svelte';
import type { Id } from './tipos';

/** O recado que a Silvea põe no alto da tela. Quem já leu dispensa, neste aparelho, e ele some no prazo. */
const LIDOS = 'silvea:recados-lidos';
function lidos(): Id[] {
  try {
    return JSON.parse(localStorage.getItem(LIDOS) ?? '[]') as Id[];
  } catch {
    return [];
  }
}
class Comunicados {
  itens = $state.raw<{ id: Id; texto: string }[]>([]);
  liga(): () => void {
    const busca = (): void => void le<{ itens: { id: Id; texto: string }[] }>('/comunicados').then((r) => { const v = lidos(); this.itens = r.itens.filter((c) => !v.includes(c.id)); }, () => {});
    busca();
    const para = [aoVivo.ouve('comunicado', busca), aoVivo.ouve('recarregue', busca)];
    // O prazo vence sem ninguém avisar, e nem todo cargo tem o fio ao vivo: de tempos em tempos confere.
    const t = setInterval(() => void (document.hidden || busca()), 600_000);
    return () => {
      clearInterval(t);
      para.forEach((f) => f());
    };
  }
  vi(id: Id): void {
    this.itens = this.itens.filter((c) => c.id !== id);
    try {
      localStorage.setItem(LIDOS, JSON.stringify([...lidos(), id].slice(-30)));
    } catch {
      // Sem lugar para guardar, o recado volta na próxima entrada.
    }
  }
}
export const comunicados = new Comunicados();
