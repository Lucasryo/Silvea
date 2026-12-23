import { SvelteMap } from 'svelte/reactivity';
import { ErroApi, le, pede, recado, semConexao } from '../../nucleo/api';
import { uuid7 } from '../../nucleo/id';
import type { Id } from '../../nucleo/tipos';
import type { Alimento, Item, Medida, Meta, Plano, Porcao, Refeicao } from './tipos';
import { porcaoDe, porHora, soma, todos } from './regra';

/** Cada alimento já visto nesta sessão. A conta da linha anda na hora, sem esperar o servidor. */
export const despensa = new SvelteMap<Id, Alimento>();
export const conhece = (l: Alimento[]): Alimento[] => {
  for (const a of l) {
    // A medida ensinada agora ainda não voltou do servidor: não some da lista.
    const minhas = (despensa.get(a.id)?.medidas ?? []).filter((m) => !a.medidas.some((x) => x.nome === m.nome));
    despensa.set(a.id, minhas.length ? { ...a, medidas: [...a.medidas, ...minhas] } : a);
  }
  return l;
};
export const medidas = (i: Porcao): Medida[] => {
  const l = despensa.get(i.alimento_id)?.medidas ?? [];
  return i.medida && !l.some((m) => m.nome === i.medida) ? [...l, { nome: i.medida, gramas: i.gramas / (i.quantidade || 1) }] : l;
};
export function aprende(id: Id, m: Medida): void {
  const a = despensa.get(id);
  if (a) despensa.set(id, { ...a, medidas: [...a.medidas.filter((x) => x.nome !== m.nome), m] });
}
/** A busca de comida, com o que já foi perguntado guardado: apagar uma letra responde na hora. */
const buscas = new Map<string, Promise<Alimento[]>>();
export function procura(t: string): Promise<Alimento[]> {
  const k = t.trim().toLowerCase();
  let p = buscas.get(k);
  if (!p) {
    p = le<{ itens: Alimento[] }>(`/alimentos${k ? `?busca=${encodeURIComponent(k)}` : ''}`).then((r) => conhece(r.itens));
    p.catch(() => buscas.delete(k));
    buscas.set(k, p);
    if (buscas.size > 80) buscas.delete(buscas.keys().next().value!);
  }
  return p;
}
export const esquece = (): void => buscas.clear();

export class Mesa {
  readonly id: Id;
  p = $state.raw<Plano | null>(null);
  refeicoes = $state.raw<Refeicao[]>([]);
  nome = $state('');
  orientacoes = $state('');
  meta = $state.raw<Meta | null>(null);
  de = $state('');
  ate = $state('');
  erro = $state('');
  estado = $state<'salvo' | 'esperando' | 'salvando' | 'sem_conexao' | 'recusado' | 'conflito'>('salvo');
  recusa = $state('');
  readonly edita = $derived(this.p?.situacao === 'rascunho' || this.p?.situacao === 'modelo');
  readonly dia = $derived(soma(todos(this.refeicoes), (id) => despensa.get(id)));
  readonly porRefeicao = $derived(new Map(this.refeicoes.map((r) => [r.id, soma(r.itens, (id) => despensa.get(id)).v])));
  #t: ReturnType<typeof setTimeout> | undefined;
  #indo: Promise<void> | null = null;
  #vez = 0;

  /** `solto`: a mesa não se guarda sozinha. Quem usa decide a hora, no botão. */
  constructor(id: Id, readonly solto = false) {
    this.id = id;
  }
  async busca(): Promise<void> {
    try {
      this.#poe(await le<Plano>(`/planos-alimentares/${this.id}`));
      this.erro = '';
    } catch (e) {
      this.erro = recado(e);
    }
  }
  #poe(p: Plano): void {
    conhece(p.alimentos ?? []);
    this.p = p;
    this.refeicoes = p.refeicoes;
    this.nome = p.nome;
    this.orientacoes = p.orientacoes ?? '';
    this.meta = p.meta;
    this.de = p.de ?? '';
    this.ate = p.ate ?? '';
    this.estado = 'salvo';
    void this.#faltam();
  }
  /** Servidor que ainda não manda os alimentos junto: acha cada um pelo nome. */
  async #faltam(): Promise<void> {
    const sem = new Map(todos(this.refeicoes).filter((i) => !despensa.has(i.alimento_id)).map((i) => [i.alimento_id, i.nome]));
    for (const nome of new Set(sem.values())) await procura(nome).catch(() => {});
  }
  mexe(f: () => void): void {
    if (!this.edita) return;
    f();
    this.#vez++;
    this.estado = 'esperando';
    if (this.solto) return;
    clearTimeout(this.#t);
    this.#t = setTimeout(() => void this.guarda(), 700);
  }
  muda(id: Id, m: Partial<Refeicao>): void {
    this.mexe(() => (this.refeicoes = this.refeicoes.map((r) => (r.id === id ? { ...r, ...m } : r))));
  }
  mudaItem(r: Id, item: Id, f: (i: Item) => Item): void {
    this.mexe(() => (this.refeicoes = this.refeicoes.map((x) => (x.id === r ? { ...x, itens: x.itens.map((i) => (i.id === item ? f(i) : i)) } : x))));
  }
  poe(r: Id, a: Alimento): Item {
    conhece([a]);
    const i: Item = { ...porcaoDe(despensa.get(a.id)!), id: uuid7(), trocas: [] };
    this.mexe(() => (this.refeicoes = this.refeicoes.map((x) => (x.id === r ? { ...x, itens: [...x.itens, i] } : x))));
    return i;
  }
  tira(r: Id, item: Id): () => void {
    const antes = this.refeicoes;
    this.mexe(() => (this.refeicoes = this.refeicoes.map((x) => (x.id === r ? { ...x, itens: x.itens.filter((i) => i.id !== item) } : x))));
    return () => this.mexe(() => (this.refeicoes = antes));
  }
  /** Sobe ou desce na refeição. Na ponta, passa para a refeição vizinha. */
  anda(r: Id, item: Id, d: 1 | -1): void {
    const ri = this.refeicoes.findIndex((x) => x.id === r), l = this.refeicoes[ri]!.itens, i = l.findIndex((x) => x.id === item), n = i + d;
    const copia = this.refeicoes.map((x) => ({ ...x, itens: [...x.itens] }));
    const [x] = copia[ri]!.itens.splice(i, 1);
    if (n >= 0 && n < l.length) copia[ri]!.itens.splice(n, 0, x!);
    else {
      const v = copia[ri + d];
      if (!v) return;
      if (d > 0) v.itens.unshift(x!);
      else v.itens.push(x!);
    }
    this.mexe(() => (this.refeicoes = copia));
  }
  novaRefeicao(l: [string, string | null][]): Refeicao[] {
    const n = l.map(([nome, hora]) => ({ id: uuid7(), nome, hora, itens: [], nota: null }));
    this.mexe(() => (this.refeicoes = porHora([...this.refeicoes, ...n])));
    return n;
  }
  /** Guarda o rascunho inteiro. Se a pessoa mexeu enquanto ia, o que ela escreveu fica e vai de novo. */
  async guarda(): Promise<void> {
    if (this.solto) return;
    clearTimeout(this.#t);
    if (this.#indo) {
      await this.#indo;
      if (this.estado === 'salvo') return;
    }
    if (!this.p || !this.edita || this.estado === 'salvo' || this.estado === 'conflito') return;
    this.#indo = this.#manda().finally(() => (this.#indo = null));
    await this.#indo;
  }
  async #manda(): Promise<void> {
    const vez = this.#vez;
    this.estado = 'salvando';
    try {
      const p = await pede<Plano>('PUT', `/planos-alimentares/${this.id}`, {
        versao: this.p!.versao, nome: this.nome.trim() || 'Plano alimentar', meta: this.meta, orientacoes: this.orientacoes.trim() || null, de: this.de || null, ate: this.ate || null,
        refeicoes: this.refeicoes.map((r) => ({ ...r, nome: r.nome.trim() || 'Refeição' })),
      });
      conhece(p.alimentos ?? []);
      this.p = p;
      if (vez === this.#vez) this.estado = 'salvo';
      else {
        this.estado = 'esperando';
        this.#t = setTimeout(() => void this.guarda(), 300);
      }
    } catch (e) {
      if (semConexao(e)) {
        this.estado = 'sem_conexao';
        this.#t = setTimeout(() => void this.guarda(), 4000);
      } else {
        this.estado = e instanceof ErroApi && e.status === 409 ? 'conflito' : 'recusado';
        this.recusa = recado(e);
      }
    }
  }
  async faz(o: 'valer' | 'encerrar'): Promise<void> {
    await this.guarda();
    if (this.estado !== 'salvo') throw new ErroApi(0, 'nao_salvou', this.recusa || 'O que você mudou ainda não foi salvo. Tente de novo.');
    this.#poe(await pede<Plano>('POST', `/planos-alimentares/${this.id}/${o}`, { versao: this.p!.versao }));
  }
  get pendente(): boolean {
    return this.estado !== 'salvo';
  }
}
