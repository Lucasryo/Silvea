import { untrack } from 'svelte';
import { SvelteMap } from 'svelte/reactivity';
import { sessao } from '../nucleo/sessao.svelte';
import { partes } from '../nucleo/tempo';
import type { Compromisso, Dia, Id } from '../nucleo/tipos';

/** Os horários repartidos pelo dia em que começam, na hora da clínica. Trocar um mexe só no dia de onde ele sai e no dia aonde ele chega. */
class PorDia {
  readonly dias = new SvelteMap<Dia, readonly Compromisso[]>();
  /** Onde cada um está, e a vez em que entrou na memória: dois na mesma hora ficam sempre na mesma ordem. */
  readonly #onde = new Map<Id, { dia: Dia; vez: number }>();
  #vez = 0;

  constructor(readonly fuso: string) {}
  poe(c: Compromisso): void {
    const { dia } = partes(c.inicio, this.fuso);
    const vez = this.#onde.get(c.id)?.vez ?? this.#vez++;
    const l = this.#sem(c.id, dia);
    this.#onde.set(c.id, { dia, vez });
    let i = l.length;
    while (i && (l[i - 1]!.inicio.localeCompare(c.inicio) || this.#onde.get(l[i - 1]!.id)!.vez - vez) > 0) i--;
    l.splice(i, 0, c);
    this.dias.set(dia, l);
  }
  tira(id: Id): void {
    this.#sem(id);
    this.#onde.delete(id);
  }
  /** A lista do dia `vai` sem este horário. Se ele estava em outro dia, sai de lá. */
  #sem(id: Id, vai?: Dia): Compromisso[] {
    const estava = this.#onde.get(id)?.dia;
    const fica = (d: Dia): Compromisso[] => (this.dias.get(d) ?? []).filter((x) => x.id !== id);
    if (estava && estava !== vai) {
      const l = fica(estava);
      if (l.length) this.dias.set(estava, l);
      else this.dias.delete(estava);
    }
    return vai ? fica(vai) : [];
  }
}

/** Os horários na memória. Quem lê um dia não percorre os outros nem é chamado quando muda um horário de outro dia: a agenda não fica mais lenta a cada semana aberta. */
export class Horarios extends SvelteMap<Id, Compromisso> {
  /** O fuso da clínica muda o dia de cada um: aí tudo se reparte de novo. */
  readonly #porDia = $derived.by(() => {
    const p = new PorDia(sessao.fuso);
    untrack(() => this.forEach((c) => p.poe(c)));
    return p;
  });

  /** Os deste dia, por hora, com os cancelados. */
  doDia(dia: Dia): readonly Compromisso[] {
    return this.#porDia.dias.get(dia) ?? [];
  }
  override set(id: Id, c: Compromisso): this {
    untrack(() => this.#porDia.poe(c));
    return super.set(id, c);
  }
  override delete(id: Id): boolean {
    untrack(() => this.#porDia.tira(id));
    return super.delete(id);
  }
  override clear(): void {
    untrack(() => this.forEach((_, id) => this.#porDia.tira(id)));
    super.clear();
  }
}
