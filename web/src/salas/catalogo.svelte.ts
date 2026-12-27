import { quanto } from '../agenda/quanto.svelte';
import { ehErro, le, pede, recado } from '../nucleo/api';
import { avisos } from '../nucleo/avisos.svelte';
import { uuid7 } from '../nucleo/id';
import { aoVivo, sessao } from '../nucleo/sessao.svelte';
import type { Id } from '../nucleo/tipos';
import { anda, emOrdem, noFim, reto, type Coisa, type Motivo, type Qual, type Tipo, type Tudo } from './catalogo';

interface Ficha { tipos: Tipo; salas: Coisa; equipamentos: Coisa; motivos: Motivo }

/** A lista inteira na memória: mostra na hora, grava uma ficha por vez e volta atrás se o servidor recusar. */
export class Catalogo {
  v = $state.raw<Tudo | null>(null);
  erro = $state('');
  indo = $state.raw<ReadonlySet<Id>>(new Set());
  async busca(): Promise<void> {
    try {
      const r = await le<Tudo>('/agenda/catalogo');
      this.v = { tipos: r.tipos.map(reto), salas: r.salas.map(reto), equipamentos: r.equipamentos.map(reto), motivos: r.motivos.map(reto) };
      this.erro = '';
    } catch (e) {
      if (!this.v) this.erro = recado(e);
    }
  }
  /** Outra pessoa mexeu: busca de novo, sem tirar do campo quem está escrevendo. */
  liga(): () => void {
    void this.busca();
    return aoVivo.ouve('recarregue', () => void (this.indo.size || this.busca()));
  }
  em<Q extends Qual>(q: Q, uso?: Motivo['uso']): Ficha[Q][] {
    const l = (this.v?.[q] ?? []) as unknown as Ficha[Q][];
    return emOrdem(l.filter((x) => x.ativo && (!uso || (x as Motivo).uso === uso)));
  }
  fora<Q extends Qual>(q: Q, uso?: Motivo['uso']): Ficha[Q][] {
    const l = (this.v?.[q] ?? []) as unknown as Ficha[Q][];
    return emOrdem(l.filter((x) => !x.ativo && (!uso || (x as Motivo).uso === uso)));
  }
  #poe<Q extends Qual>(q: Q, x: Ficha[Q]): void {
    const l = this.v![q] as unknown as Ficha[Q][];
    this.v = { ...this.v!, [q]: l.some((y) => y.id === x.id) ? l.map((y) => (y.id === x.id ? x : y)) : [...l, x] };
  }
  /**
   * Quem faz o tipo só vai quando foi isso que mudou: a lista é trocada inteira no servidor, e alguém pode ter
   * entrado na agenda depois que esta tela foi aberta.
   */
  async #grava<Q extends Qual>(q: Q, x: Ficha[Q], comQuem = false): Promise<Ficha[Q]> {
    const { id, nome, ordem, ativo, versao } = x;
    const t = x as Tipo, m = x as Motivo;
    const corpo = {
      versao, nome, ordem, ativo,
      ...(q === 'motivos' && { uso: m.uso }),
      ...(q === 'tipos' && { duracao_min: t.duracao_min, cor: t.cor, preparo: t.preparo, preco: t.preco, retorno_dias: t.retorno_dias, online: t.online, por_video: t.por_video, especialidade: t.especialidade ?? null, ...(comQuem && { profissionais: t.profissionais }), ...(!versao && t.preco !== null && sessao.pode('ConfigurarFaturamento') && { na_tabela: true }) }),
    };
    this.indo = new Set([...this.indo, id]);
    try {
      const r = reto(await pede<Ficha[Q]>('PUT', `/agenda/${q}/${id}`, corpo));
      const novo = { ...x, ...r };
      this.#poe(q, novo);
      // Quem abrir o Marcar agora já vê o preço novo.
      if (q === 'tipos') quanto.esquece();
      return novo;
    } finally {
      this.indo = new Set([...this.indo].filter((i) => i !== id));
    }
  }
  async #falhou(e: unknown, nome: string): Promise<void> {
    if (ehErro(e, 'versao_antiga')) {
      await this.busca();
      avisos.ruim(`${nome} mudou em outro computador. Mostrei como está agora.`);
    } else avisos.ruim(recado(e));
  }
  /** Muda uma ficha. O Desfazer vem do passo que o servidor criou. */
  async muda<Q extends Qual>(q: Q, x: Ficha[Q], m: Partial<Ficha[Q]>, diz: string, volta?: () => void): Promise<boolean> {
    this.#poe(q, { ...x, ...m });
    try {
      await this.#grava(q, { ...x, ...m }, 'profissionais' in m);
      avisos.mostra(diz, volta);
      return true;
    } catch (e) {
      this.#poe(q, x);
      await this.#falhou(e, x.nome);
      return false;
    }
  }
  async cria<Q extends Qual>(q: Q, nome: string, m: Omit<Ficha[Q], keyof Coisa>, diz: string): Promise<Ficha[Q] | null> {
    const x = { id: uuid7(), nome: nome.trim(), ordem: noFim(this.v?.[q] ?? []), ativo: true, versao: 0, ...m } as unknown as Ficha[Q];
    try {
      const r = await this.#grava(q, x, true);
      avisos.mostra(diz);
      return r;
    } catch (e) {
      avisos.ruim(recado(e));
      return null;
    }
  }
  async move<Q extends Qual>(q: Q, id: Id, para: number, uso?: Motivo['uso']): Promise<void> {
    const l = this.em(q, uso);
    const novas = anda(l, id, para);
    if (!novas.length) return;
    const antes = novas.map((n) => ({ id: n.id, ordem: l.find((x) => x.id === n.id)!.ordem }));
    const nome = l.find((x) => x.id === id)!.nome;
    const diz = `${nome}: ${Math.min(para, l.length - 1) + 1}º lugar.`;
    // Uma ficha só: o próprio passo desfaz. Várias: volta a ordem de todas.
    if (await this.#ordena(q, novas)) avisos.mostra(diz, novas.length > 1 ? () => void this.#ordena(q, antes) : undefined);
  }
  async #ordena<Q extends Qual>(q: Q, novas: { id: Id; ordem: number }[]): Promise<boolean> {
    const acha = (id: Id): Ficha[Q] => (this.v![q] as unknown as Ficha[Q][]).find((x) => x.id === id)!;
    for (const n of novas) this.#poe(q, { ...acha(n.id), ordem: n.ordem });
    try {
      for (const n of novas) await this.#grava(q, acha(n.id));
      return true;
    } catch (e) {
      await this.#falhou(e, 'A lista');
      await this.busca();
      return false;
    }
  }
}
