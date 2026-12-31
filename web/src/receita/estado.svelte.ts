import { ehErro, ErroApi, le, pede } from '../nucleo/api';
import { Fila, type EstadoFila } from '../nucleo/fila';
import { copia, igual, type Copia } from '../nucleo/guarda';
import { uuid7 } from '../nucleo/id';
import { sessao } from '../nucleo/sessao.svelte';
import type { AvisoReceita, Id, ItemReceita, Medicamento, Receita } from '../nucleo/tipos';
import { aindaValem, ligaAvisos } from './avisa';
import { comoTomar, faltaDe, itemDe, leInstrucao, totalDepois } from './leitura';

/** Um item na tela. A chave não muda quando a ordem muda: é ela que liga o aviso ao remédio certo. */
export interface Linha extends ItemReceita { chave: string; total: number }
const chave = (): string => uuid7();
const linhas = (v: ItemReceita[]): Linha[] => v.map((i) => ({ ...i, chave: chave(), total: 0 }));
/** Só o que vai para o servidor. `folha` é ele quem diz. */
const limpo = ({ chave: _c, total: _t, folha: _f, lista: _l, ...i }: Linha & { folha?: unknown; lista?: unknown }): ItemReceita => i;
const mesmos = (a: ItemReceita[], b: ItemReceita[]): boolean => {
  const so = (v: ItemReceita[]): unknown[] => v.map((i) => limpo({ chave: '', total: 0, ...i }));
  return igual(so(a), so(b));
};

/** Item sem nome ainda não é item: fica só na tela até a pessoa dizer o que é. */
const comNome = (v: Linha[]): Linha[] => v.filter((x) => x.nome.trim().length >= 2);

export class Receituario {
  dados = $state.raw<Receita>() as Receita;
  linhas = $state.raw<Linha[]>([]);
  avisos = $state.raw<(AvisoReceita & { chave: string })[]>([]);
  estado = $state<EstadoFila>('salvo');
  salvoEm = $state(sessao.agora);
  recusa = $state('');
  outro = $state.raw<Receita | null>(null);
  readonly id: Id;
  minha = $derived.by(() => this.dados.situacao === 'rascunho' && sessao.pode('Prescrever') && this.dados.profissional.id === sessao.eu?.usuario.profissional_id);
  #fila: Fila<Linha[]>;
  #copia: Copia<Linha[]>;
  #tentou: Linha[] | null = null;

  constructor(r: Receita) {
    this.id = r.id;
    this.#copia = copia(r.id, () => this.#fila.versao);
    this.#recebe(r);
    this.#fila = new Fila<Linha[]>(r.versao, {
      manda: (v, n) => this.#manda(v, n),
      entende: (e) => (ehErro(e, 'versao_antiga', 'assinada') ? 'conflito' : e instanceof ErroApi && (e.status === 0 || e.status >= 500) ? 'repete' : 'recusado'),
      muda: (e, erro) => {
        this.estado = e;
        if (e === 'salvo') this.salvoEm = sessao.agora;
        this.recusa = e === 'recusado' && erro instanceof ErroApi ? erro.message : '';
        if (e === 'conflito') void this.#confere();
      },
      guarda: this.#copia,
    });
    const g = this.minha ? this.#copia.antiga() : null;
    if (!g || mesmos(g.v, r.itens)) this.#copia.tira();
    else {
      this.linhas = g.v;
      if (g.versao === r.versao) this.#fila.poe(g.v);
      else {
        this.estado = 'conflito';
        this.outro = r;
      }
    }
  }
  #recebe(r: Receita): void {
    this.dados = r;
    this.linhas = linhas(r.itens);
    this.#avisa(r, this.linhas);
  }
  #avisa(r: Receita, de: Linha[]): void {
    this.avisos = ligaAvisos(r.avisos, de.map((x) => x.chave));
  }
  async #manda(v: Linha[], versao: number, segura = false): Promise<{ versao: number }> {
    v = comNome(v);
    this.#tentou = v;
    const r = await pede<Receita>('PUT', `/receitas/${this.id}`, { versao, itens: v.map(limpo) }, { tentativas: 1, segura });
    this.#copia.remarca(r.versao);
    this.dados = r;
    this.#avisa(r, v);
    const folha = new Map(v.map((x, i) => [x.chave, r.itens[i]]));
    this.linhas = this.linhas.map((x) => ({ ...x, ...(folha.get(x.chave)?.folha && { folha: folha.get(x.chave)!.folha! }), ...(folha.get(x.chave)?.lista && { lista: folha.get(x.chave)!.lista! }) }));
    return r;
  }
  async #confere(): Promise<void> {
    try {
      const r = await le<Receita>(`/receitas/${this.id}`);
      const nossa = mesmos(r.itens, comNome(this.linhas)) || (this.#tentou && mesmos(r.itens, this.#tentou));
      if (r.situacao === 'rascunho' && nossa) {
        this.dados = r;
        this.#fila.resolve(r.versao, mesmos(r.itens, this.linhas) ? null : this.linhas);
      } else this.outro = r;
    } catch {
      setTimeout(() => this.estado === 'conflito' && !this.outro && void this.#confere(), 4000);
    }
  }
  resolve(ficaComOMeu: boolean): void {
    const r = this.outro;
    if (!r) return;
    this.outro = null;
    if (ficaComOMeu && r.situacao === 'rascunho') {
      this.dados = r;
      this.#fila.resolve(r.versao, this.linhas);
    } else {
      this.#recebe(r);
      this.#fila.resolve(r.versao, null);
    }
  }
  #muda(v: Linha[]): void {
    this.linhas = v;
    this.avisos = aindaValem(this.avisos, v.map((x) => x.chave));
    // Remédio sem nome ainda não é item: espera a pessoa escolher.
    this.#fila.poe(v);
  }
  poe(m: Pick<Medicamento, 'nome' | 'unidade' | 'tipo'> & { id: Id | null }, frase = '', quantidade = 0): string {
    const n: Linha = { ...itemDe(m, frase, quantidade), chave: chave(), total: quantidade === leInstrucao(frase).quantidade ? 0 : quantidade };
    this.#muda([...this.linhas, n]);
    return n.chave;
  }
  /** Item de prescrição, que não é remédio: entra inteiro, como está escrito. */
  poeItem(i: ItemReceita): string {
    const n: Linha = { ...i, chave: chave(), total: 0 };
    this.#muda([...this.linhas, n]);
    return n.chave;
  }
  mexe(k: string, p: Partial<Pick<ItemReceita, 'nome' | 'instrucao' | 'vezes' | 'se_precisar' | 'dias' | 'continuo'>>): void {
    this.#muda(this.linhas.map((x) => (x.chave === k ? { ...x, ...p } : x)));
  }
  /** O mesmo lugar e o mesmo jeito de tomar, com outro remédio. */
  troca(k: string, m: Pick<Medicamento, 'nome' | 'unidade' | 'tipo'> & { id: Id | null }): void {
    this.avisos = this.avisos.filter((a) => a.chave !== k);
    this.#muda(this.linhas.map((x) => (x.chave === k ? { ...itemDe(m, x.unidade === m.unidade ? comoTomar(x) : ''), chave: k, total: 0 } : x)));
  }
  escreve(k: string, frase: string): void {
    this.#muda(this.linhas.map((x) => {
      if (x.chave !== k) return x;
      const total = totalDepois(x, comoTomar(x), frase);
      return { ...x, ...itemDe({ id: x.medicamento_id, nome: x.nome, unidade: x.unidade, tipo: x.tipo }, frase, total), total };
    }));
  }
  conta(k: string, total: number): void {
    this.#muda(this.linhas.map((x) => (x.chave === k ? { ...x, total, quantidade: total } : x)));
  }
  ajusta(k: string, p: Partial<Pick<ItemReceita, 'unidade' | 'tipo'>>): void {
    this.#muda(this.linhas.map((x) => (x.chave === k ? { ...x, ...p } : x)));
  }
  tira(k: string): () => void {
    const antes = this.linhas;
    this.#muda(antes.filter((x) => x.chave !== k));
    return () => this.#muda(antes);
  }
  get faltando(): Linha[] {
    return this.linhas.filter((x) => faltaDe(x));
  }
  get pendente(): boolean {
    return this.#fila.pendente;
  }
  acorda(): void {
    this.#fila.acorda();
  }
  guardaTudo(): Promise<boolean> {
    return this.#fila.esvazia();
  }
  despede(): void {
    const v = this.#fila.resto();
    if (v) void this.#manda(v, this.#fila.versao, true).catch(() => {});
  }
  larga(): void {
    const f = this.#fila;
    void f.esvazia().finally(() => f.encerra());
  }
  async #depois(r: Receita): Promise<void> {
    this.#recebe(r);
    this.#fila.resolve(r.versao, null);
  }
  async assina(pin: string, cientes: { id: string; justificativa?: string }[]): Promise<void> {
    if (!(await this.guardaTudo())) throw new ErroApi(0, 'sem_conexao', 'A receita ainda não foi salva. Espere a conexão voltar.');
    try {
      await this.#depois(await pede<Receita>('POST', `/receitas/${this.id}/assinar`, { versao: this.#fila.versao, pin, cientes }, { repete: true }));
    } catch (e) {
      // Apareceu alergia ou aviso novo entre abrir e assinar: mostra antes de deixar tentar de novo.
      if (ehErro(e, 'aviso_sem_ciencia', 'falta_justificativa')) await this.recarrega();
      // Já estava assinada: quase sempre foi este mesmo pedido, que valeu e a resposta se perdeu no caminho.
      if (!ehErro(e, 'assinada')) throw e;
      await this.#depois(await le<Receita>(`/receitas/${this.id}`));
    }
  }
  async cancela(pin: string, motivo: string): Promise<void> {
    await this.#depois(await pede<Receita>('POST', `/receitas/${this.id}/cancelar`, { versao: this.dados.versao, pin, motivo }));
  }
  async descarta(): Promise<void> {
    await pede('DELETE', `/receitas/${this.id}`, undefined, { repete: true });
    this.#fila.resolve(this.#fila.versao, null);
    this.#fila.encerra();
  }
  /** Busca os avisos de novo sem tirar o que a pessoa escreveu. */
  async recarrega(): Promise<void> {
    if (!(await this.guardaTudo())) return;
    const r = await le<Receita>(`/receitas/${this.id}`);
    if (this.pendente || !mesmos(r.itens, this.linhas)) return;
    this.dados = r;
    this.#avisa(r, this.linhas);
  }
}
