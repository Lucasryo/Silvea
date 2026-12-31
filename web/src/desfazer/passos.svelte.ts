import { untrack } from 'svelte';
import { SvelteSet } from 'svelte/reactivity';
import { ErroApi, le, pede, quandoFizer, recado } from '../nucleo/api';
import { avisos } from '../nucleo/avisos.svelte';
import { naFolha } from '../areas/palavras.svelte';
import type { Origem } from '../pecas/lugar';
import { leCabecalho, semPergunta, type PassoFeito, type PassoNaLista, type Previa, TIRA } from './regra';

export interface Aberto { id: string; refaz: boolean; previa: Previa | null; de?: Origem | undefined }

/**
 * Todo o desfazer do sistema passa por aqui. Cada escrita volta do servidor com o passo que ela criou: o recado
 * da tela ganha "Desfazer" sozinho, e a tela que não deu recado nenhum ganha um com o nome do passo.
 */
class Passos {
  /** O cartão com o que volta, o que vai junto e o que fica. */
  aberto = $state.raw<Aberto | null>(null);
  /** A gaveta com a história do dia. */
  historia = $state.raw<{ de?: Origem | undefined } | null>(null);
  /** Muda a cada passo, para quem mostra uma lista de passos ler de novo. */
  vez = $state(0);
  /** O último passo desta aba, para quem quer guardar o Desfazer junto do que fez. */
  recente = $state.raw<PassoFeito | null>(null);
  /** O que foi desfeito nesta aba. Refazer tira daqui. */
  readonly desfeitos = new SvelteSet<string>();
  #calado = false;
  #ouvem = new Set<() => void>();

  /** Quem guarda dado na memória e precisa saber que um passo voltou. */
  aoVoltar(f: () => void): () => void {
    this.#ouvem.add(f);
    return () => this.#ouvem.delete(f);
  }

  /** Para a tela que já abriu com o que está guardado: só o passo dado depois dela pede outra leitura. Chame ao montar. */
  aoPassar(f: () => void): void {
    let vez = untrack(() => this.vez);
    $effect(() => {
      if (this.vez === vez) return;
      vez = this.vez;
      untrack(f);
    });
  }

  liga(): () => void {
    quandoFizer((c) => {
      const p = leCabecalho(c);
      if (p) this.#fez(p);
    });
    return () => quandoFizer(null);
  }
  #fez(p: PassoFeito): void {
    this.vez++;
    if (!p.desfaz) this.recente = p;
    if (this.#calado || !p.pode) return;
    const volta = (): void => void this.volta(p.original ?? p.id, !!p.desfaz);
    avisos.oferece(naFolha(p.titulo), volta);
  }

  /** Volta o passo. Se há algo para a pessoa ler ou decidir antes, abre o cartão. */
  async volta(id: string, refaz = false, de?: Origem): Promise<void> {
    try {
      const p = await le<Previa>(`/passos/${id}/${refaz ? 'refazer' : 'desfazer'}`);
      if (semPergunta(p)) await this.confirma(id, refaz, p, {});
      else this.aberto = { id, refaz, previa: p, de };
    } catch (e) {
      const nova = previaDe(e);
      if (nova) this.aberto = { id, refaz, previa: nova, de };
      else avisos.ruim(recado(e));
    }
  }
  /**
   * O botão que anda para trás no cartão de um horário é o mesmo desfazer, para perguntar do dinheiro que entrou
   * junto. Devolve se achou o passo; sem ele, ou sem direito sobre ele, a tela segue pelo caminho simples.
   */
  async voltaDe(compromisso: string, acao: string, de?: Origem): Promise<boolean> {
    try {
      const { itens } = await le<{ itens: PassoNaLista[] }>(`/passos?compromisso_id=${compromisso}`);
      const p = itens.find((x) => x.alvo === 'compromisso' && x.acao === acao && !x.desfaz && !x.desfeito);
      if (!p?.pode_desfazer) return false;
      await this.volta(p.id, false, de);
      return true;
    } catch {
      return false;
    }
  }
  /** Volta o último passo de uma coisa só, como um recebimento. Devolve se havia o que voltar. */
  async voltaDa(alvo: string, de?: Origem): Promise<boolean> {
    try {
      const { itens } = await le<{ itens: PassoNaLista[] }>(`/passos?alvo_id=${alvo}`);
      const p = itens.find((x) => !x.desfaz && !x.desfeito);
      if (!p?.pode_desfazer) return false;
      await this.volta(p.id, false, de);
      return true;
    } catch {
      return false;
    }
  }
  /** O que não some por ter história sai de uso, sem trocar de tela. Volta como qualquer outra mudança. */
  async tiraDeUso(acao: string, id: string): Promise<void> {
    const t = TIRA[acao]!;
    const x = (await le<{ itens: { id: string; nome: string; ativo: boolean; versao: number }[] }>(t.lista)).itens.find((i) => i.id === id);
    if (!x?.ativo) return void avisos.mostra(x ? `${x.nome} já está fora de uso.` : 'Já está fora de uso.');
    await pede('PATCH', `${t.rota}/${id}`, { versao: x.versao, ativo: false }, { repete: true });
    avisos.mostra(`${x.nome} saiu de uso. O que já foi registrado continua guardado.`);
  }
  async confirma(id: string, refaz: boolean, p: Previa, o: { junto?: string[]; motivo?: string; pin?: string; em?: unknown }): Promise<void> {
    this.#calado = true;
    try {
      await pede('POST', `/passos/${id}/${refaz ? 'refazer' : 'desfazer'}`, { versao: p.versao, ...o }, { repete: true });
    } finally {
      this.#calado = false;
    }
    if (refaz) this.desfeitos.delete(id);
    else this.desfeitos.add(id);
    for (const f of this.#ouvem) f();
    avisos.mostra(refaz ? `Feito de novo: ${p.titulo}` : `Desfeito: ${p.titulo}`, () => void this.volta(id, !refaz), refaz ? 'Desfazer' : 'Refazer');
  }
  /** Ctrl+Z: o último passo desta pessoa que ainda dá para voltar. Com Shift, o último que ela voltou. */
  async ultimo(refaz: boolean): Promise<void> {
    try {
      const { itens } = await le<{ itens: PassoNaLista[] }>('/passos?meus=true');
      const p = itens.find((x) => (refaz ? x.pode_refazer : x.pode_desfazer));
      if (p) await this.volta(p.id, refaz);
      else avisos.mostra(refaz ? 'Nada para refazer.' : 'Nada seu para desfazer agora.');
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
}
export const passos = new Passos();

/** Alguém mexeu enquanto a pessoa lia: o erro já traz a prévia nova. */
export const previaDe = (e: unknown): Previa | null => (e instanceof ErroApi && e.codigo === 'previa_velha' ? ((e.corpo as { previa?: Previa } | undefined)?.previa ?? null) : null);
