import { le, pede } from '../../nucleo/api';
import { uuid7 } from '../../nucleo/id';
import type { Id } from '../../nucleo/tipos';
import type { Avaliacao, Contado, Ficha } from '../tipos';
import { casa, ordemDe } from '../areas.svelte';
import { pendentes } from '../pendente.svelte';
import { SISTEMAS, type ParteId } from '../sistemas';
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
const meio = new Map<string, { t: Textos; nota: string }>();
/** Em que parte da consulta a ficha mora. Sem uma, ela abre por cima do texto. */
const parteDe = (ficha: string): ParteId | null => Object.values(SISTEMAS).flatMap((s) => s.partes).find((p) => p.fichas?.includes(ficha))?.id ?? null;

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
  nota = $state('');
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
    const m = meio.get(this.#chave);
    this.t = m ? { ...m.t } : {};
    this.nota = m?.nota ?? '';
    this.#avisa();
  }
  /** O que está digitado fica à mão e a consulta sabe. Tudo apagado, não há o que guardar. */
  #avisa(): void {
    const t = $state.snapshot(this.t), tem = Object.values(t).some((x) => x?.trim());
    if (tem || this.nota.trim()) meio.set(this.#chave, { t, nota: this.nota });
    else meio.delete(this.#chave);
    if (!this.atendimento) return;
    if (!tem) return pendentes.tira(this.atendimento, this.f.id);
    const ruim = this.celulas.find((c) => erroDe(c.campo, t[c.k]));
    pendentes.poe(this.atendimento, { id: this.f.id, nome: this.f.nome, parte: parteDe(this.f.id), falta: ruim ? `Confira ${ruim.campo.nome.toLowerCase()}.` : '', guarda: () => this.guarda(), larga: () => this.limpa() });
  }
  escreveNota(v: string): void {
    this.nota = v;
    this.#avisa();
  }
  limpa(): void {
    this.#id = uuid7();
    this.t = {};
    this.nota = '';
    this.#avisa();
  }
  async busca(): Promise<void> {
    const r = await le<{ itens: Avaliacao[] }>(`/pacientes/${this.paciente}/avaliacoes?ficha=${this.f.id}`);
    this.antes = r.itens;
    this.leu = true;
  }
  poe(k: string, v: string): void {
    this.t[k] = v;
    this.#avisa();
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
  async guarda(conferido = false): Promise<Avaliacao> {
    const a = await pede<Avaliacao>('POST', `/pacientes/${this.paciente}/avaliacoes`, { id: this.#id, ficha: this.f.id, valores: valoresDe(this.f, this.t), nota: this.nota.trim() || null, atendimento_id: this.atendimento, ...(conferido && { conferido }) }, { repete: true });
    this.limpa();
    this.antes = [a, ...this.antes];
    return a;
  }
}
