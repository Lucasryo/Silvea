import { agenda } from '../agenda/estado.svelte';
import { le, recado } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import type { Id, Lista, Paciente, PacienteDaLista } from '../nucleo/tipos';

export type Quais = '' | 'hoje' | 'sumidos' | 'convenio' | 'sem_telefone';
type Contas = Partial<Record<'todos' | Exclude<Quais, '' | 'hoje'>, number>>;
type Resposta = Lista<PacienteDaLista> & { contas?: Contas };

/** A lista fica viva entre uma ficha e outra: voltar encontra o mesmo filtro, as mesmas linhas e a mesma altura. */
class Pacientes {
  texto = $state('');
  quais = $state<Quais>('');
  itens = $state.raw<PacienteDaLista[]>([]);
  cursor = $state<string | null>(null);
  /** Só vem de servidor que sabe filtrar. Sem isto, os filtros dele não aparecem. */
  contas = $state.raw<Contas | null>(null);
  buscou = $state(false);
  indo = $state(false);
  erro = $state('');
  vez = $state('');
  rolagem = 0;
  repetidos = $state<number | null>(null);
  #corta: AbortController | undefined;
  #t: ReturnType<typeof setTimeout> | undefined;

  /** Quem passa pela clínica hoje sai da agenda, que já está na memória. */
  readonly deHoje = $derived(new Map(agenda.doDia(sessao.hoje).map((c) => [c.paciente.id, c])));
  readonly ordem = $derived(this.quais === 'hoje' ? [...this.deHoje.keys()] : this.itens.map((x) => x.id));

  digita(): void {
    if (this.quais === 'hoje' && this.texto.trim()) this.quais = '';
    clearTimeout(this.#t);
    this.#t = setTimeout(() => void this.busca(), 160);
  }
  troca(q: Quais): void {
    this.quais = q;
    this.vez = '';
    if (q !== 'hoje') void this.busca();
  }
  async busca(mais = false): Promise<void> {
    if (mais && (this.indo || !this.cursor)) return;
    this.#corta?.abort();
    const c = (this.#corta = new AbortController());
    const q = new URLSearchParams({ busca: this.texto.trim() });
    if (this.quais && this.quais !== 'hoje') q.set('quais', this.quais);
    if (mais) q.set('cursor', this.cursor!);
    this.indo = true;
    try {
      const l = await le<Resposta>(`/pacientes?${q}`, { sinal: c.signal });
      this.itens = mais ? [...this.itens, ...l.itens] : l.itens;
      this.cursor = l.cursor ?? null;
      if (l.contas) this.contas = l.contas;
      this.erro = '';
      this.buscou = true;
      if (!mais && !this.itens.some((x) => x.id === this.vez)) this.vez = this.texto.trim() ? (this.itens[0]?.id ?? '') : '';
    } catch (e) {
      if (!c.signal.aborted) this.erro = recado(e);
    }
    if (this.#corta === c) this.indo = false;
  }
  contaRepetidos(): void {
    if (sessao.pode('EditarPaciente')) void le<{ itens: unknown[] }>('/repetidos').then((r) => (this.repetidos = r.itens.length), () => {});
  }
  mudou(p: Paciente): void {
    this.itens = this.itens.map((x) => (x.id === p.id ? { ...x, ...p, proximo: x.proximo } : x));
  }
  /** Anda na mesma ordem da lista de onde a pessoa veio. */
  vizinho(id: Id, d: 1 | -1): Id | null {
    const i = this.ordem.indexOf(id);
    return i < 0 ? null : (this.ordem[i + d] ?? null);
  }
}
export const pacientes = new Pacientes();
