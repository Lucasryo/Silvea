import { le, pede } from '../../nucleo/api';
import { uuid7 } from '../../nucleo/id';
import type { Id } from '../../nucleo/tipos';
import type { Avaliacao, Contado, Ficha } from '../tipos';
import { casa, ordemDe } from '../areas.svelte';
import { celulas, erroDe, fichasDe, valoresDe, type Textos } from './regra';

let lista: Promise<Ficha[]> | null = null;
/** As definições moram no servidor e não mudam no meio do dia. A ordem é a de quem atende: primeiro as da área dele, depois as outras da clínica. */
export const fichasDaClinica = (): Promise<Ficha[]> =>
  (lista ??= Promise.all([le<{ itens: Ficha[] }>('/fichas'), casa.busca()])
    .then(([r, a]) => fichasDe(r.itens, a.minha, ordemDe(a)))
    .catch((e: unknown) => {
      lista = null;
      throw e;
    }));

/** O que foi digitado e ainda não foi guardado. Fechar a gaveta sem querer não perde medida nenhuma. */
const meio = new Map<string, Textos>();

export class Folha {
  readonly f: Ficha;
  readonly paciente: Id;
  readonly atendimento: Id | null;
  readonly #chave: string;
  t = $state<Textos>({});
  antes = $state.raw<Avaliacao[]>([]);
  conta = $state.raw<Contado>({ contas: {}, faltou: {} });
  contando = $state(false);
  leu = $state(false);
  #id = uuid7();
  readonly celulas;
  readonly valores = $derived.by(() => valoresDe(this.f, this.t));
  readonly n = $derived(Object.values(this.t).filter((x) => x?.trim()).length);
  readonly erros = $derived.by(() => this.celulas.filter((c) => erroDe(c.campo, this.t[c.k])));

  constructor(f: Ficha, paciente: Id, atendimento: Id | null) {
    this.f = f;
    this.paciente = paciente;
    this.atendimento = atendimento;
    this.#chave = `${paciente}/${f.id}`;
    this.celulas = celulas(f);
    this.t = meio.get(this.#chave) ?? {};
  }
  async busca(): Promise<void> {
    const r = await le<{ itens: Avaliacao[] }>(`/pacientes/${this.paciente}/avaliacoes?ficha=${this.f.id}`);
    this.antes = r.itens;
    this.leu = true;
  }
  poe(k: string, v: string): void {
    this.t[k] = v;
    meio.set(this.#chave, { ...this.t });
  }
  /** A conta ao vivo é do servidor: a mesma fórmula que vai gravar. A resposta de um pedido velho não passa por cima. */
  #vez = 0;
  async calcula(): Promise<void> {
    const v = ++this.#vez;
    this.contando = true;
    try {
      const r = await pede<Contado>('POST', `/fichas/${this.f.id}/conta`, { paciente_id: this.paciente, valores: this.valores }, { repete: true });
      if (v === this.#vez) this.conta = r;
    } finally {
      if (v === this.#vez) this.contando = false;
    }
  }
  async guarda(nota: string): Promise<Avaliacao> {
    const a = await pede<Avaliacao>('POST', `/pacientes/${this.paciente}/avaliacoes`, { id: this.#id, ficha: this.f.id, valores: this.valores, nota: nota.trim() || null, atendimento_id: this.atendimento }, { repete: true });
    meio.delete(this.#chave);
    this.#id = uuid7();
    this.t = {};
    this.antes = [a, ...this.antes];
    return a;
  }
}
